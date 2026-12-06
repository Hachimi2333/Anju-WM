//! Shared EGL context provider bridging Smithay's `GlesRenderer` EGL group
//! with `anju_flutter::EglContextCallbacks` (works identically on DRM and Winit).

use std::ffi::{c_void, CStr};
use std::sync::Mutex;

use anju_flutter::EglContextCallbacks;
use anyhow::{Context, Result};
use smithay::backend::egl::context::ContextPriority;
use smithay::backend::egl::EGLContext;
use tracing::warn;

/// Wrapper asserting `Send` for an `EGLContext` exclusively guarded by a `Mutex`.
struct ThreadLockedEglContext(EGLContext);

// SAFETY: EGL contexts may be made current on any thread so long as a single context is never
// bound simultaneously on two threads. Each `ThreadLockedEglContext` is owned exclusively by a
// dedicated `Mutex` and only made current by Flutter's dedicated raster or resource thread.
unsafe impl Send for ThreadLockedEglContext {}

/// Provides Flutter's dedicated shared `render` and `resource` EGL contexts created in the
/// same share group as Smithay's primary `GlesRenderer` context.
pub struct SharedEglCallbacks {
    render_ctx: Mutex<ThreadLockedEglContext>,
    resource_ctx: Mutex<ThreadLockedEglContext>,
}

impl SharedEglCallbacks {
    /// Creates two shared surfaceless EGL contexts from Smithay's primary `EGLContext`.
    pub fn from_primary(primary: &EGLContext) -> Result<Self> {
        let display = primary.display();

        let render_ctx =
            EGLContext::new_shared_with_priority(display, primary, ContextPriority::High)
                .or_else(|_| EGLContext::new_shared(display, primary))
                .context("failed to create shared Flutter render EGLContext")?;

        let resource_ctx = EGLContext::new_shared(display, primary)
            .context("failed to create shared Flutter resource EGLContext")?;

        Ok(Self {
            render_ctx: Mutex::new(ThreadLockedEglContext(render_ctx)),
            resource_ctx: Mutex::new(ThreadLockedEglContext(resource_ctx)),
        })
    }
}

impl EglContextCallbacks for SharedEglCallbacks {
    fn make_render_current(&self) -> bool {
        let Ok(guard) = self.render_ctx.lock() else {
            return false;
        };
        // SAFETY: Surfaceless context activation exclusively on Flutter's raster thread.
        match unsafe { guard.0.make_current() } {
            Ok(()) => true,
            Err(err) => {
                warn!(error = ?err, "failed to make Flutter render EGLContext current");
                false
            }
        }
    }

    fn clear_render_current(&self) -> bool {
        let Ok(guard) = self.render_ctx.lock() else {
            return false;
        };
        match guard.0.unbind() {
            Ok(()) => true,
            Err(err) => {
                warn!(error = ?err, "failed to clear Flutter render EGLContext");
                false
            }
        }
    }

    fn make_resource_current(&self) -> bool {
        let Ok(guard) = self.resource_ctx.lock() else {
            return false;
        };
        // SAFETY: Surfaceless context activation exclusively on Flutter's resource/IO thread.
        match unsafe { guard.0.make_current() } {
            Ok(()) => true,
            Err(err) => {
                warn!(error = ?err, "failed to make Flutter resource EGLContext current");
                false
            }
        }
    }

    fn get_proc_address(&self, proc_name: &CStr) -> *const c_void {
        let Ok(name) = proc_name.to_str() else {
            return std::ptr::null();
        };
        // SAFETY: `eglGetProcAddress` is safe to call with a valid UTF-8 GL/EGL symbol name.
        unsafe { smithay::backend::egl::get_proc_address(name) }
    }
}
