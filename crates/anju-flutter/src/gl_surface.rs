//! Offscreen triple-buffered OpenGL / OpenGL ES FBO swapchain and EGL callback
//! bridge for Flutter's OpenGL renderer backend.

use std::ffi::{c_char, c_int, c_uint, c_void, CStr};
use std::mem::size_of;
use std::sync::{Arc, Mutex};

use anju_flutter_sys as sys;
use calloop::ping::Ping;
use tracing::{debug, error, trace, warn};

use crate::external_texture::{ExternalTextureRegistry, GL_RGBA, GL_RGBA8, GL_TEXTURE_2D};

// Standard OpenGL / OpenGL ES 2.0 & 3.0 constants.
const GL_NO_ERROR: c_uint = 0;
const GL_UNSIGNED_BYTE: c_uint = 0x1401;
const GL_LINEAR: c_int = 0x2601;
const GL_CLAMP_TO_EDGE: c_int = 0x812F;
const GL_TEXTURE_MAG_FILTER: c_uint = 0x2800;
const GL_TEXTURE_MIN_FILTER: c_uint = 0x2801;
const GL_TEXTURE_WRAP_S: c_uint = 0x2802;
const GL_TEXTURE_WRAP_T: c_uint = 0x2803;
const GL_TEXTURE_BINDING_2D: c_uint = 0x8069;
const GL_FRAMEBUFFER: c_uint = 0x8D40;
const GL_FRAMEBUFFER_BINDING: c_uint = 0x8CA6;
const GL_RENDERBUFFER: c_uint = 0x8D41;
const GL_RENDERBUFFER_BINDING: c_uint = 0x8CA7;
const GL_COLOR_ATTACHMENT0: c_uint = 0x8CE0;
const GL_DEPTH_STENCIL_ATTACHMENT: c_uint = 0x821A;
const GL_STENCIL_ATTACHMENT: c_uint = 0x8D20;
const GL_DEPTH24_STENCIL8: c_uint = 0x88F0;
const GL_STENCIL_INDEX8: c_uint = 0x8D48;
const GL_FRAMEBUFFER_COMPLETE: c_uint = 0x8CD5;

/// Number of offscreen FBO/texture slots in the swapchain.
///
/// Triple buffering guarantees one slot is always free for Flutter's raster thread
/// while Smithay is sampling the previous slot and a newer completed frame waits.
const SWAPCHAIN_SLOTS: usize = 3;

/// Backend-agnostic EGL context management interface implemented by the compositor
/// (works identically for DRM/GBM and Winit backends).
pub trait EglContextCallbacks: Send + Sync + 'static {
    /// Make Flutter's dedicated render EGLContext current on the calling thread.
    fn make_render_current(&self) -> bool;

    /// Clear (unbind) the current EGLContext on the calling thread.
    fn clear_render_current(&self) -> bool;

    /// Make Flutter's dedicated resource upload EGLContext current on the calling thread.
    fn make_resource_current(&self) -> bool;

    /// Resolve an OpenGL / OpenGL ES / EGL procedure address by null-terminated C name.
    fn get_proc_address(&self, proc_name: &CStr) -> *const c_void;
}

/// Metadata for a completed offscreen frame rendered by Flutter into the shared EGL group.
///
/// The texture uses standard OpenGL offscreen FBO orientation: row `0` (`v = 0.0`) corresponds
/// to the bottom edge of the Flutter viewport and row `height - 1` (`v = 1.0`) corresponds to
/// the top edge (`y_inverted = true` in Wayland/Smithay coordinate conventions).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentedFrame {
    /// OpenGL `GL_TEXTURE_2D` texture object name (`GLuint`) readable from the compositor context.
    pub texture_id: u32,
    /// Physical width of the texture in pixels.
    pub width: i32,
    /// Physical height of the texture in pixels.
    pub height: i32,
    /// Monotonically increasing presentation counter.
    pub sequence: u64,
}

#[derive(Debug, Default, Clone, Copy)]
struct SurfaceSlot {
    fbo: u32,
    texture: u32,
    rbo: u32,
    width: i32,
    height: i32,
}

impl SurfaceSlot {
    const fn matches_size(&self, width: i32, height: i32) -> bool {
        self.fbo != 0 && self.texture != 0 && self.width == width && self.height == height
    }
}

/// Dynamically loaded GLES2/GL3 functions used to manage offscreen FBOs.
struct GlFunctions {
    gen_framebuffers: unsafe extern "C" fn(c_int, *mut c_uint),
    delete_framebuffers: unsafe extern "C" fn(c_int, *const c_uint),
    bind_framebuffer: unsafe extern "C" fn(c_uint, c_uint),
    framebuffer_texture_2d: unsafe extern "C" fn(c_uint, c_uint, c_uint, c_uint, c_int),
    framebuffer_renderbuffer: unsafe extern "C" fn(c_uint, c_uint, c_uint, c_uint),
    check_framebuffer_status: unsafe extern "C" fn(c_uint) -> c_uint,
    gen_renderbuffers: unsafe extern "C" fn(c_int, *mut c_uint),
    delete_renderbuffers: unsafe extern "C" fn(c_int, *const c_uint),
    bind_renderbuffer: unsafe extern "C" fn(c_uint, c_uint),
    renderbuffer_storage: unsafe extern "C" fn(c_uint, c_uint, c_int, c_int),
    gen_textures: unsafe extern "C" fn(c_int, *mut c_uint),
    delete_textures: unsafe extern "C" fn(c_int, *const c_uint),
    bind_texture: unsafe extern "C" fn(c_uint, c_uint),
    tex_image_2d: unsafe extern "C" fn(
        c_uint,
        c_int,
        c_int,
        c_int,
        c_int,
        c_int,
        c_uint,
        c_uint,
        *const c_void,
    ),
    tex_parameteri: unsafe extern "C" fn(c_uint, c_uint, c_int),
    get_integerv: unsafe extern "C" fn(c_uint, *mut c_int),
    get_error: unsafe extern "C" fn() -> c_uint,
    flush: unsafe extern "C" fn(),
}

// SAFETY: Resolved GL function pointers are static driver entry points valid for the EGL process.
unsafe impl Send for GlFunctions {}
// SAFETY: Function pointers are immutable after resolution.
unsafe impl Sync for GlFunctions {}

impl GlFunctions {
    fn resolve(egl: &dyn EglContextCallbacks) -> Option<Self> {
        unsafe fn load<T>(egl: &dyn EglContextCallbacks, name: &CStr) -> Option<T> {
            let ptr = egl.get_proc_address(name);
            if ptr.is_null() {
                error!(proc = ?name, "failed to resolve required OpenGL function");
                return None;
            }
            // SAFETY: Caller supplies the exact C function pointer signature matching `name`.
            Some(unsafe { std::mem::transmute_copy::<*const c_void, T>(&ptr) })
        }

        // SAFETY: Each symbol is resolved to its standard GLES2/OpenGL C signature.
        unsafe {
            Some(Self {
                gen_framebuffers: load(egl, c"glGenFramebuffers")?,
                delete_framebuffers: load(egl, c"glDeleteFramebuffers")?,
                bind_framebuffer: load(egl, c"glBindFramebuffer")?,
                framebuffer_texture_2d: load(egl, c"glFramebufferTexture2D")?,
                framebuffer_renderbuffer: load(egl, c"glFramebufferRenderbuffer")?,
                check_framebuffer_status: load(egl, c"glCheckFramebufferStatus")?,
                gen_renderbuffers: load(egl, c"glGenRenderbuffers")?,
                delete_renderbuffers: load(egl, c"glDeleteRenderbuffers")?,
                bind_renderbuffer: load(egl, c"glBindRenderbuffer")?,
                renderbuffer_storage: load(egl, c"glRenderbufferStorage")?,
                gen_textures: load(egl, c"glGenTextures")?,
                delete_textures: load(egl, c"glDeleteTextures")?,
                bind_texture: load(egl, c"glBindTexture")?,
                tex_image_2d: load(egl, c"glTexImage2D")?,
                tex_parameteri: load(egl, c"glTexParameteri")?,
                get_integerv: load(egl, c"glGetIntegerv")?,
                get_error: load(egl, c"glGetError")?,
                flush: load(egl, c"glFlush")?,
            })
        }
    }

    unsafe fn destroy_slot(&self, slot: &mut SurfaceSlot) {
        // SAFETY: Caller ensures Flutter's render GL context is current on this thread.
        unsafe {
            if slot.fbo != 0 {
                (self.delete_framebuffers)(1, &slot.fbo);
                slot.fbo = 0;
            }
            if slot.rbo != 0 {
                (self.delete_renderbuffers)(1, &slot.rbo);
                slot.rbo = 0;
            }
            if slot.texture != 0 {
                (self.delete_textures)(1, &slot.texture);
                slot.texture = 0;
            }
        }
        slot.width = 0;
        slot.height = 0;
    }

    unsafe fn attach_stencil_renderbuffer(&self, width: i32, height: i32) -> u32 {
        // SAFETY: Caller has our offscreen FBO bound on Flutter's current render context.
        unsafe {
            let mut rbo: c_uint = 0;
            (self.gen_renderbuffers)(1, &mut rbo);
            if rbo == 0 {
                return 0;
            }
            (self.bind_renderbuffer)(GL_RENDERBUFFER, rbo);

            // Try packed GL_DEPTH24_STENCIL8 first (GLES 3.0 / Desktop GL), then GL_STENCIL_INDEX8.
            while (self.get_error)() != GL_NO_ERROR {}
            (self.renderbuffer_storage)(GL_RENDERBUFFER, GL_DEPTH24_STENCIL8, width, height);
            if (self.get_error)() == GL_NO_ERROR {
                (self.framebuffer_renderbuffer)(
                    GL_FRAMEBUFFER,
                    GL_DEPTH_STENCIL_ATTACHMENT,
                    GL_RENDERBUFFER,
                    rbo,
                );
                if (self.check_framebuffer_status)(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE {
                    return rbo;
                }
                (self.framebuffer_renderbuffer)(
                    GL_FRAMEBUFFER,
                    GL_DEPTH_STENCIL_ATTACHMENT,
                    GL_RENDERBUFFER,
                    0,
                );
            }

            while (self.get_error)() != GL_NO_ERROR {}
            (self.renderbuffer_storage)(GL_RENDERBUFFER, GL_STENCIL_INDEX8, width, height);
            if (self.get_error)() == GL_NO_ERROR {
                (self.framebuffer_renderbuffer)(
                    GL_FRAMEBUFFER,
                    GL_STENCIL_ATTACHMENT,
                    GL_RENDERBUFFER,
                    rbo,
                );
                if (self.check_framebuffer_status)(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE {
                    return rbo;
                }
                (self.framebuffer_renderbuffer)(
                    GL_FRAMEBUFFER,
                    GL_STENCIL_ATTACHMENT,
                    GL_RENDERBUFFER,
                    0,
                );
            }

            (self.delete_renderbuffers)(1, &rbo);
            0
        }
    }

    unsafe fn allocate_slot(&self, slot: &mut SurfaceSlot, width: i32, height: i32) -> bool {
        // SAFETY: Caller guarantees Flutter's render GL context is current on this thread.
        unsafe {
            self.destroy_slot(slot);

            let mut prev_fbo: c_int = 0;
            let mut prev_tex: c_int = 0;
            let mut prev_rbo: c_int = 0;
            (self.get_integerv)(GL_FRAMEBUFFER_BINDING, &mut prev_fbo);
            (self.get_integerv)(GL_TEXTURE_BINDING_2D, &mut prev_tex);
            (self.get_integerv)(GL_RENDERBUFFER_BINDING, &mut prev_rbo);

            // Clear any prior driver error before probing GL_RGBA8 vs GL_RGBA.
            while (self.get_error)() != GL_NO_ERROR {}

            let mut tex: c_uint = 0;
            (self.gen_textures)(1, &mut tex);
            if tex == 0 {
                error!("glGenTextures returned 0");
                return false;
            }

            (self.bind_texture)(GL_TEXTURE_2D, tex);
            (self.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            (self.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            (self.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            (self.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);

            // Prefer sized GL_RGBA8 (GLES 3.0 / Desktop GL), falling back to GL_RGBA (GLES 2.0).
            (self.tex_image_2d)(
                GL_TEXTURE_2D,
                0,
                GL_RGBA8 as c_int,
                width,
                height,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                std::ptr::null(),
            );
            if (self.get_error)() != GL_NO_ERROR {
                (self.tex_image_2d)(
                    GL_TEXTURE_2D,
                    0,
                    GL_RGBA as c_int,
                    width,
                    height,
                    0,
                    GL_RGBA,
                    GL_UNSIGNED_BYTE,
                    std::ptr::null(),
                );
                let err = (self.get_error)();
                if err != GL_NO_ERROR {
                    error!(
                        gl_error = err,
                        width, height, "glTexImage2D failed for Flutter FBO"
                    );
                    (self.bind_texture)(GL_TEXTURE_2D, prev_tex as c_uint);
                    (self.delete_textures)(1, &tex);
                    return false;
                }
            }

            let mut fbo: c_uint = 0;
            (self.gen_framebuffers)(1, &mut fbo);
            if fbo == 0 {
                error!("glGenFramebuffers returned 0");
                (self.bind_texture)(GL_TEXTURE_2D, prev_tex as c_uint);
                (self.delete_textures)(1, &tex);
                return false;
            }

            (self.bind_framebuffer)(GL_FRAMEBUFFER, fbo);
            (self.framebuffer_texture_2d)(
                GL_FRAMEBUFFER,
                GL_COLOR_ATTACHMENT0,
                GL_TEXTURE_2D,
                tex,
                0,
            );

            // Attach a depth/stencil renderbuffer so Skia/Impeller hardware clipping and
            // rounded-corner shadows work without fallback artifacts.
            let rbo = self.attach_stencil_renderbuffer(width, height);
            (self.bind_renderbuffer)(GL_RENDERBUFFER, prev_rbo as c_uint);

            let status = (self.check_framebuffer_status)(GL_FRAMEBUFFER);
            (self.bind_framebuffer)(GL_FRAMEBUFFER, prev_fbo as c_uint);
            (self.bind_texture)(GL_TEXTURE_2D, prev_tex as c_uint);

            if status != GL_FRAMEBUFFER_COMPLETE {
                error!(status, width, height, "Flutter offscreen FBO is incomplete");
                (self.delete_framebuffers)(1, &fbo);
                if rbo != 0 {
                    (self.delete_renderbuffers)(1, &rbo);
                }
                (self.delete_textures)(1, &tex);
                return false;
            }

            slot.fbo = fbo;
            slot.texture = tex;
            slot.rbo = rbo;
            slot.width = width;
            slot.height = height;
            debug!(
                fbo,
                texture = tex,
                rbo,
                width,
                height,
                "allocated Flutter offscreen FBO slot"
            );
            true
        }
    }
}

/// Pure triple-buffer slot index state machine (separated for deterministic unit testing).
#[derive(Debug, Default)]
struct SwapchainState {
    slots: [SurfaceSlot; SWAPCHAIN_SLOTS],
    /// Slot currently being rendered into by Flutter's raster thread.
    rendering_slot: Option<usize>,
    /// Most recently presented slot from Flutter.
    latest_slot: Option<usize>,
    /// Slot currently held/composited by Smithay on the main thread.
    display_slot: Option<usize>,
    /// Monotonic count of presented frames.
    sequence: u64,
    /// Sequence number last consumed by `take_latest_frame`.
    consumed_sequence: u64,
}

impl SwapchainState {
    /// Pick a slot index that is neither currently displayed by Smithay nor awaiting consumption.
    fn pick_render_slot(&self) -> usize {
        for idx in 0..SWAPCHAIN_SLOTS {
            if Some(idx) != self.latest_slot && Some(idx) != self.display_slot {
                return idx;
            }
        }
        // Mathematically unreachable with SWAPCHAIN_SLOTS == 3 because latest_slot and
        // display_slot occupy at most 2 distinct indices, but keep a total fallback.
        0
    }

    fn mark_presented(&mut self, fbo_id: u32) -> Option<PresentedFrame> {
        let idx = self
            .rendering_slot
            .take()
            .filter(|&i| fbo_id == 0 || self.slots[i].fbo == fbo_id)
            .or_else(|| {
                self.slots
                    .iter()
                    .position(|s| s.fbo == fbo_id && fbo_id != 0)
            })?;

        self.latest_slot = Some(idx);
        self.sequence = self.sequence.wrapping_add(1);
        let slot = self.slots[idx];
        Some(PresentedFrame {
            texture_id: slot.texture,
            width: slot.width,
            height: slot.height,
            sequence: self.sequence,
        })
    }

    fn take_latest_frame(&mut self) -> Option<PresentedFrame> {
        if self.sequence == self.consumed_sequence {
            return None;
        }
        let idx = self.latest_slot?;
        self.display_slot = Some(idx);
        self.consumed_sequence = self.sequence;
        let slot = self.slots[idx];
        Some(PresentedFrame {
            texture_id: slot.texture,
            width: slot.width,
            height: slot.height,
            sequence: self.sequence,
        })
    }

    fn current_frame(&mut self) -> Option<PresentedFrame> {
        if let Some(idx) = self.display_slot {
            let slot = self.slots[idx];
            if slot.texture != 0 {
                return Some(PresentedFrame {
                    texture_id: slot.texture,
                    width: slot.width,
                    height: slot.height,
                    sequence: self.consumed_sequence,
                });
            }
        }
        self.take_latest_frame()
    }
}

/// Manages Flutter's triple-buffered offscreen FBO swapchain in the shared EGL context group.
pub struct GlSurfacePool {
    egl: Arc<dyn EglContextCallbacks>,
    gl: Mutex<Option<GlFunctions>>,
    state: Mutex<SwapchainState>,
    frame_ping: Ping,
}

impl GlSurfacePool {
    /// Create a new offscreen surface pool paired with a `calloop::ping::Ping` frame notifier.
    pub fn new(egl: Arc<dyn EglContextCallbacks>, frame_ping: Ping) -> Self {
        Self {
            egl,
            gl: Mutex::new(None),
            state: Mutex::new(SwapchainState::default()),
            frame_ping,
        }
    }

    /// Return the latest presented Flutter frame if a new frame has arrived since the last call,
    /// advancing the compositor's active display slot so Flutter never overwrites it mid-composite.
    #[must_use]
    pub fn take_latest_frame(&self) -> Option<PresentedFrame> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        state.take_latest_frame()
    }

    /// Return the currently displayed frame (or promote the latest presented frame if none yet).
    ///
    /// Useful for cursor-only or client-only repaints when Flutter has not drawn a new frame.
    #[must_use]
    pub fn current_frame(&self) -> Option<PresentedFrame> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        state.current_frame()
    }

    /// Ensure GL functions are resolved (must be called with a valid GL context current).
    fn with_gl<R>(&self, f: impl FnOnce(&GlFunctions) -> R) -> Option<R> {
        let mut guard = self.gl.lock().unwrap_or_else(|poison| poison.into_inner());
        if guard.is_none() {
            *guard = GlFunctions::resolve(self.egl.as_ref());
        }
        guard.as_ref().map(f)
    }

    /// Acquire (and allocate/resize if necessary) an offscreen FBO for Flutter's raster thread.
    pub(crate) fn acquire_fbo(&self, width: u32, height: u32) -> u32 {
        let Ok(w) = i32::try_from(width) else {
            warn!(width, "Flutter requested FBO width exceeding i32::MAX");
            return 0;
        };
        let Ok(h) = i32::try_from(height) else {
            warn!(height, "Flutter requested FBO height exceeding i32::MAX");
            return 0;
        };
        if w <= 0 || h <= 0 {
            trace!(w, h, "skipping zero-sized FBO request");
            return 0;
        }

        let (slot_idx, mut slot, needs_alloc) = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            let idx = state.pick_render_slot();
            let slot = state.slots[idx];
            let needs_alloc = !slot.matches_size(w, h);
            state.rendering_slot = Some(idx);
            (idx, slot, needs_alloc)
        };

        if !needs_alloc {
            return slot.fbo;
        }

        let allocated = self
            .with_gl(|gl| {
                // SAFETY: `fbo_with_frame_info_callback` runs on Flutter's raster thread after
                // `make_current`, so Flutter's render EGL context is current.
                unsafe { gl.allocate_slot(&mut slot, w, h) }
            })
            .unwrap_or(false);

        if !allocated {
            return 0;
        }

        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        state.slots[slot_idx] = slot;
        slot.fbo
    }

    /// Finalize the rendered FBO, flush GL commands, publish the completed texture, and wake Smithay.
    pub(crate) fn present_fbo(&self, fbo_id: u32) -> bool {
        let flushed = self
            .with_gl(|gl| {
                // SAFETY: `present_with_info` runs on Flutter's raster thread with render context current.
                unsafe {
                    (gl.flush)();
                }
            })
            .is_some();

        if !flushed {
            warn!("present_with_info invoked before GL functions were resolved");
        }

        let presented = {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            state.mark_presented(fbo_id)
        };

        match presented {
            Some(frame) => {
                trace!(
                    tex = frame.texture_id,
                    w = frame.width,
                    h = frame.height,
                    seq = frame.sequence,
                    "presented Flutter frame"
                );
                self.frame_ping.ping();
                true
            }
            None => {
                warn!(
                    fbo_id,
                    "present_with_info could not match rendered FBO slot"
                );
                false
            }
        }
    }

    /// Destroy all allocated FBOs and textures on Flutter's render EGL context during shutdown.
    pub(crate) fn destroy_all(&self) {
        if !self.egl.make_render_current() {
            warn!("could not make Flutter render context current during GL cleanup");
            return;
        }

        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let gl_guard = self.gl.lock().unwrap_or_else(|poison| poison.into_inner());
        if let Some(gl) = gl_guard.as_ref() {
            for slot in &mut state.slots {
                // SAFETY: Render EGL context was successfully made current above.
                unsafe { gl.destroy_slot(slot) };
            }
        }
        state.rendering_slot = None;
        state.latest_slot = None;
        state.display_slot = None;
        drop(gl_guard);
        drop(state);

        if !self.egl.clear_render_current() {
            warn!("failed to clear Flutter render context after GL cleanup");
        }
    }
}

/// Shared OpenGL callback bundle stored behind `FlutterOpenGLRendererConfig` `user_data`.
pub(crate) struct GlCallbackContext {
    pub(crate) egl: Arc<dyn EglContextCallbacks>,
    pub(crate) surface_pool: Arc<GlSurfacePool>,
    pub(crate) external_textures: Arc<ExternalTextureRegistry>,
}

/// Construct `sys::FlutterRendererConfig` wired to our OpenGL callbacks.
pub(crate) fn build_renderer_config() -> sys::FlutterRendererConfig {
    let opengl = sys::FlutterOpenGLRendererConfig {
        struct_size: size_of::<sys::FlutterOpenGLRendererConfig>(),
        make_current: Some(gl_make_current_cb),
        clear_current: Some(gl_clear_current_cb),
        make_resource_current: Some(gl_make_resource_current_cb),
        fbo_reset_after_present: true,
        gl_proc_resolver: Some(gl_proc_resolver_cb),
        gl_external_texture_frame_callback: Some(gl_external_texture_frame_cb),
        fbo_with_frame_info_callback: Some(gl_fbo_with_frame_info_cb),
        present_with_info: Some(gl_present_with_info_cb),
        ..Default::default()
    };

    sys::FlutterRendererConfig {
        type_: sys::FlutterRendererType_kOpenGL,
        __bindgen_anon_1: sys::FlutterRendererConfig__bindgen_ty_1 { open_gl: opengl },
    }
}

/// Helper extracting `&GlCallbackContext` from `EngineCallbackContext` passed as `user_data`.
///
/// The actual `user_data` pointer passed to `FlutterEngineInitialize` is
/// `*const crate::engine::EngineCallbackContext`.
unsafe fn get_gl_ctx<'a>(user_data: *mut c_void) -> Option<&'a GlCallbackContext> {
    if user_data.is_null() {
        return None;
    }
    // SAFETY: `user_data` points to a live `EngineCallbackContext` for the entire engine lifetime.
    let ctx = unsafe { &*user_data.cast::<crate::engine::EngineCallbackContext>() };
    Some(&ctx.gl)
}

unsafe extern "C" fn gl_make_current_cb(user_data: *mut c_void) -> bool {
    // SAFETY: Validated non-null `EngineCallbackContext`.
    let Some(ctx) = (unsafe { get_gl_ctx(user_data) }) else {
        return false;
    };
    ctx.egl.make_render_current()
}

unsafe extern "C" fn gl_clear_current_cb(user_data: *mut c_void) -> bool {
    // SAFETY: Validated non-null `EngineCallbackContext`.
    let Some(ctx) = (unsafe { get_gl_ctx(user_data) }) else {
        return false;
    };
    ctx.egl.clear_render_current()
}

unsafe extern "C" fn gl_make_resource_current_cb(user_data: *mut c_void) -> bool {
    // SAFETY: Validated non-null `EngineCallbackContext`.
    let Some(ctx) = (unsafe { get_gl_ctx(user_data) }) else {
        return false;
    };
    ctx.egl.make_resource_current()
}

unsafe extern "C" fn gl_fbo_with_frame_info_cb(
    user_data: *mut c_void,
    frame_info: *const sys::FlutterFrameInfo,
) -> u32 {
    if frame_info.is_null() {
        return 0;
    }
    // SAFETY: `user_data` is `EngineCallbackContext` and `frame_info` is provided by Flutter.
    let (Some(ctx), info) = (unsafe { get_gl_ctx(user_data) }, unsafe { &*frame_info }) else {
        return 0;
    };
    ctx.surface_pool
        .acquire_fbo(info.size.width, info.size.height)
}

unsafe extern "C" fn gl_present_with_info_cb(
    user_data: *mut c_void,
    present_info: *const sys::FlutterPresentInfo,
) -> bool {
    if present_info.is_null() {
        return false;
    }
    // SAFETY: `user_data` is `EngineCallbackContext` and `present_info` is provided by Flutter.
    let (Some(ctx), info) = (unsafe { get_gl_ctx(user_data) }, unsafe { &*present_info }) else {
        return false;
    };
    ctx.surface_pool.present_fbo(info.fbo_id)
}

unsafe extern "C" fn gl_proc_resolver_cb(
    user_data: *mut c_void,
    proc_name: *const c_char,
) -> *mut c_void {
    if proc_name.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: `user_data` is `EngineCallbackContext` and `proc_name` is a NUL-terminated C string.
    let (Some(ctx), name) = (unsafe { get_gl_ctx(user_data) }, unsafe {
        CStr::from_ptr(proc_name)
    }) else {
        return std::ptr::null_mut();
    };
    ctx.egl.get_proc_address(name).cast_mut()
}

unsafe extern "C" fn gl_external_texture_frame_cb(
    user_data: *mut c_void,
    texture_id: i64,
    width: usize,
    height: usize,
    texture_out: *mut sys::FlutterOpenGLTexture,
) -> bool {
    // SAFETY: `user_data` is `EngineCallbackContext` and `texture_out` is provided by Flutter.
    let Some(ctx) = (unsafe { get_gl_ctx(user_data) }) else {
        return false;
    };
    // SAFETY: Delegates to validated `populate_flutter_texture`.
    unsafe {
        ctx.external_textures
            .populate_flutter_texture(texture_id, width, height, texture_out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn populate_fake_slots(st: &mut SwapchainState) {
        for (i, slot) in st.slots.iter_mut().enumerate() {
            slot.fbo = (i as u32) + 10;
            slot.texture = (i as u32) + 100;
            slot.width = 1920;
            slot.height = 1080;
        }
    }

    #[test]
    fn triple_buffer_never_overwrites_displayed_or_pending_slot() {
        let mut st = SwapchainState::default();
        populate_fake_slots(&mut st);

        // Frame 1 rendered into slot 0 and acquired by compositor (display_slot = 0).
        let s0 = st.pick_render_slot();
        assert_eq!(s0, 0);
        st.rendering_slot = Some(s0);
        let f1 = st.mark_presented(10).expect("present frame 1");
        assert_eq!(f1.texture_id, 100);
        let acquired1 = st.take_latest_frame().expect("acquire frame 1");
        assert_eq!(acquired1.texture_id, 100);
        assert_eq!(st.display_slot, Some(0));

        // No new frame -> take_latest_frame returns None, current_frame still returns slot 0.
        assert!(st.take_latest_frame().is_none());
        assert_eq!(st.current_frame().map(|f| f.texture_id), Some(100));

        // Frame 2 renders while slot 0 is displayed -> picks slot 1.
        let s1 = st.pick_render_slot();
        assert_eq!(s1, 1);
        st.rendering_slot = Some(s1);
        let _ = st.mark_presented(11).expect("present frame 2");

        // Frame 3 renders BEFORE compositor acquires frame 2 -> must avoid slot 0 AND slot 1 -> picks slot 2!
        let s2 = st.pick_render_slot();
        assert_eq!(s2, 2);
        st.rendering_slot = Some(s2);
        let _ = st.mark_presented(12).expect("present frame 3");

        // Compositor now acquires latest -> jumps cleanly to slot 2 (texture 102).
        let acquired3 = st.take_latest_frame().expect("acquire frame 3");
        assert_eq!(acquired3.texture_id, 102);
        assert_eq!(acquired3.sequence, 3);
    }
}
