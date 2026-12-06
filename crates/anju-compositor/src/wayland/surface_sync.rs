//! Imports committed Wayland (`wl_shm` and `dmabuf`) client buffers into Smithay's
//! `GlesRenderer`, composites multi-subsurface trees (such as Firefox / Chromium / Electron)
//! into offscreen `GlesTexture`s when child `wl_subsurface`s are present, flushes GL
//! commands across the shared EGL group, and publishes updated `ExternalTextureDescriptor`s
//! to `anju-flutter`.

use std::collections::{HashMap, HashSet};

use anju_flutter::{
    ExternalTextureDescriptor, FlutterEngine, GL_RGBA8, GL_TEXTURE_2D, GL_TEXTURE_EXTERNAL_OES,
};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::surface::{
    render_elements_from_surface_tree, WaylandSurfaceRenderElement,
};
use smithay::backend::renderer::element::{Element, Kind};
use smithay::backend::renderer::gles::{ffi, GlesRenderer, GlesTexture};
use smithay::backend::renderer::utils::{
    draw_render_elements, import_surface_tree, with_renderer_surface_state,
};
use smithay::backend::renderer::{Bind, Color32F, Frame, Offscreen, Renderer, Texture};
use smithay::reexports::wayland_server::backend::ObjectId;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::Resource;
use smithay::utils::{Physical, Point, Rectangle, Size, Transform};
use smithay::wayland::compositor::get_children;
use tracing::{trace, warn};

/// Tracks dirty client root surfaces and retains double-buffered `GlesTexture` handles
/// on the main compositor thread so GL textures stay valid while Flutter samples them.
#[derive(Default)]
pub struct SurfaceSync {
    dirty_ids: HashSet<ObjectId>,
    dirty_surfaces: Vec<WlSurface>,
    /// Double-buffered texture retention per external texture ID (`[current, previous]`).
    retained: HashMap<i64, [Option<GlesTexture>; 2]>,
    /// Double-buffered offscreen compositing targets for windows with child `wl_subsurface`s.
    offscreen_targets: HashMap<i64, [Option<GlesTexture>; 2]>,
}

impl SurfaceSync {
    /// Creates an empty surface synchronizer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks root `surface` as needing buffer import/compositing on the next pass.
    pub fn mark_dirty(&mut self, surface: WlSurface) {
        let id = surface.id();
        if self.dirty_ids.insert(id) {
            self.dirty_surfaces.push(surface);
        }
    }

    /// Releases retained and offscreen `GlesTexture` handles for a destroyed external texture ID.
    pub fn release_texture(&mut self, texture_id: i64) {
        self.retained.remove(&texture_id);
        self.offscreen_targets.remove(&texture_id);
    }

    /// Returns `true` when at least one committed surface tree is queued for GL sync.
    #[must_use]
    pub fn has_dirty(&self) -> bool {
        !self.dirty_surfaces.is_empty()
    }

    /// Imports all dirty surface trees into `renderer`, composites child `wl_subsurface`s
    /// offscreen when present, calls `glFlush()`, and updates Flutter's external textures.
    pub fn sync_dirty<F>(
        &mut self,
        renderer: &mut GlesRenderer,
        flutter: Option<&FlutterEngine>,
        output_scale: f64,
        lookup_texture_id: F,
    ) -> usize
    where
        F: Fn(&WlSurface) -> Option<i64>,
    {
        if self.dirty_surfaces.is_empty() {
            return 0;
        }

        self.dirty_ids.clear();
        let batch = std::mem::take(&mut self.dirty_surfaces);
        let mut updates: Vec<(i64, ExternalTextureDescriptor)> = Vec::new();
        let scale = if output_scale.is_finite() && output_scale > 0.0 {
            output_scale
        } else {
            1.0
        };

        for surface in &batch {
            if !surface.is_alive() {
                continue;
            }
            if let Err(err) = import_surface_tree(renderer, surface) {
                warn!(error = ?err, "failed to import committed Wayland surface tree");
                continue;
            }

            let Some(texture_id) = lookup_texture_id(surface) else {
                continue;
            };

            let descriptor = if surface_tree_has_subsurfaces(surface) {
                self.composite_subsurface_tree(renderer, surface, texture_id, scale)
            } else {
                self.import_single_surface(renderer, surface, texture_id)
            };

            if let Some(desc) = descriptor {
                updates.push((texture_id, desc));
            }
        }

        if updates.is_empty() {
            return 0;
        }

        // Flush GL commands on Smithay's primary EGL context so newly uploaded or composited
        // textures are immediately coherent when Flutter's shared render context samples them.
        if let Err(err) = renderer.with_context(|gl| {
            // SAFETY: `with_context` makes Smithay's GLES context current for this closure.
            unsafe {
                gl.Flush();
            }
        }) {
            warn!(error = ?err, "glFlush failed after surface texture sync");
        }

        let count = updates.len();
        if let Some(engine) = flutter {
            for (texture_id, desc) in updates {
                trace!(
                    texture_id,
                    ?desc,
                    "publishing Wayland external texture to Flutter"
                );
                if let Err(err) = engine.update_external_texture(texture_id, desc) {
                    warn!(texture_id, error = %err, "failed to update Flutter external texture");
                }
            }
        }

        count
    }

    /// Zero-copy fast path for single-surface windows (GTK4/Nautilus, Terminal, XWayland).
    fn import_single_surface(
        &mut self,
        renderer: &mut GlesRenderer,
        surface: &WlSurface,
        texture_id: i64,
    ) -> Option<ExternalTextureDescriptor> {
        let ctx_id = renderer.context_id();
        let tex: GlesTexture = with_renderer_surface_state(surface, |state| {
            state.texture::<GlesTexture>(ctx_id).cloned()
        })
        .flatten()?;

        let size = tex.size();
        if size.w <= 0 || size.h <= 0 {
            return None;
        }

        let gl_name = tex.tex_id();
        let gl_target = detect_gl_texture_target(renderer, gl_name);

        // Retain current + previous GlesTexture on the main thread so Flutter's raster
        // thread never samples a destroyed GL object name across the shared EGL group.
        let slot = self.retained.entry(texture_id).or_insert([None, None]);
        slot[1] = slot[0].take();
        slot[0] = Some(tex);

        Some(ExternalTextureDescriptor::new(
            gl_target,
            gl_name,
            GL_RGBA8,
            size.w as usize,
            size.h as usize,
        ))
    }

    /// Composites a root surface plus all child `wl_subsurface`s (e.g. Firefox, Chromium,
    /// Electron) into a double-buffered offscreen `GlesTexture`.
    fn composite_subsurface_tree(
        &mut self,
        renderer: &mut GlesRenderer,
        root_surface: &WlSurface,
        texture_id: i64,
        scale: f64,
    ) -> Option<ExternalTextureDescriptor> {
        let elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
            render_elements_from_surface_tree(
                renderer,
                root_surface,
                Point::<i32, Physical>::from((0, 0)),
                scale,
                1.0,
                Kind::Unspecified,
            );
        if elements.is_empty() {
            return None;
        }

        let target_size = compute_surface_tree_physical_size(root_surface, &elements, scale);
        if target_size.w <= 0 || target_size.h <= 0 {
            return None;
        }

        // Recycle the previous offscreen slot if dimensions match so we alternate buffers
        // cleanly without overwriting the texture currently sampled by Flutter's raster thread.
        let slots = self
            .offscreen_targets
            .entry(texture_id)
            .or_insert([None, None]);
        let mut target_tex = match slots[1].take() {
            Some(mut existing) => {
                if existing.size() == (target_size.w, target_size.h).into()
                    && existing.is_unique_reference()
                {
                    existing
                } else {
                    match renderer
                        .create_buffer(Fourcc::Abgr8888, (target_size.w, target_size.h).into())
                    {
                        Ok(tex) => tex,
                        Err(err) => {
                            warn!(
                                texture_id,
                                width = target_size.w,
                                height = target_size.h,
                                error = ?err,
                                "failed to allocate offscreen subsurface composite texture"
                            );
                            return None;
                        }
                    }
                }
            }
            None => match renderer
                .create_buffer(Fourcc::Abgr8888, (target_size.w, target_size.h).into())
            {
                Ok(tex) => tex,
                Err(err) => {
                    warn!(
                        texture_id,
                        width = target_size.w,
                        height = target_size.h,
                        error = ?err,
                        "failed to allocate offscreen subsurface composite texture"
                    );
                    return None;
                }
            },
        };

        let damage_rect = Rectangle::from_size(target_size);
        let render_result: Result<(), smithay::backend::renderer::gles::GlesError> = (|| {
            let mut framebuffer = renderer.bind(&mut target_tex)?;
            let mut frame = renderer.render(&mut framebuffer, target_size, Transform::Normal)?;
            frame.clear(Color32F::TRANSPARENT, &[damage_rect])?;
            draw_render_elements(&mut frame, scale, &elements, &[damage_rect])?;
            let _sync = frame.finish()?;
            Ok(())
        })();

        if let Err(err) = render_result {
            warn!(texture_id, error = ?err, "failed to composite subsurface tree offscreen");
            return None;
        }

        let gl_name = target_tex.tex_id();
        slots[1] = slots[0].take();
        slots[0] = Some(target_tex);

        Some(ExternalTextureDescriptor::new(
            GL_TEXTURE_2D,
            gl_name,
            GL_RGBA8,
            target_size.w as usize,
            target_size.h as usize,
        ))
    }
}

/// Returns `true` when `surface` currently has any attached child `wl_subsurface`s.
fn surface_tree_has_subsurfaces(surface: &WlSurface) -> bool {
    !get_children(surface).is_empty()
}

/// Determines the physical pixel dimensions for an offscreen subsurface-tree composite.
fn compute_surface_tree_physical_size(
    root_surface: &WlSurface,
    elements: &[WaylandSurfaceRenderElement<GlesRenderer>],
    scale: f64,
) -> Size<i32, Physical> {
    if let Some(root_logical) =
        with_renderer_surface_state(root_surface, |st| st.surface_size()).flatten()
    {
        if root_logical.w > 0 && root_logical.h > 0 {
            let w = (f64::from(root_logical.w) * scale).round() as i32;
            let h = (f64::from(root_logical.h) * scale).round() as i32;
            return Size::from((w.max(1), h.max(1)));
        }
    }

    let mut max_w = 0;
    let mut max_h = 0;
    for elem in elements {
        let geo = elem.geometry(scale.into());
        max_w = max_w.max(geo.loc.x + geo.size.w);
        max_h = max_h.max(geo.loc.y + geo.size.h);
    }
    Size::from((max_w.max(0), max_h.max(0)))
}

/// Determines whether `gl_name` is bound as `GL_TEXTURE_2D` or `GL_TEXTURE_EXTERNAL_OES`.
///
/// Per OpenGL ES 3.0, binding an external OES texture object to `GL_TEXTURE_2D` raises
/// `GL_INVALID_OPERATION`, allowing accurate detection without accessing Smithay internals.
fn detect_gl_texture_target(renderer: &mut GlesRenderer, gl_name: u32) -> u32 {
    renderer
        .with_context(|gl| {
            // SAFETY: `with_context` makes Smithay's primary GLES context current.
            unsafe {
                let mut prev_2d: ffi::types::GLint = 0;
                gl.GetIntegerv(ffi::TEXTURE_BINDING_2D, &mut prev_2d);
                while gl.GetError() != ffi::NO_ERROR {}
                gl.BindTexture(ffi::TEXTURE_2D, gl_name);
                let err = gl.GetError();
                gl.BindTexture(ffi::TEXTURE_2D, prev_2d as ffi::types::GLuint);
                while gl.GetError() != ffi::NO_ERROR {}
                if err == ffi::NO_ERROR {
                    GL_TEXTURE_2D
                } else {
                    GL_TEXTURE_EXTERNAL_OES
                }
            }
        })
        .unwrap_or(GL_TEXTURE_2D)
}
