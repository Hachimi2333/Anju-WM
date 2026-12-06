//! Safe Smithay `RenderElement<GlesRenderer>` blitting Flutter's offscreen OpenGL FBO
//! texture onto Winit or DRM scanout without taking ownership of Flutter's GL texture ID.

use std::sync::OnceLock;

use anju_flutter::PresentedFrame;
use smithay::backend::renderer::element::{Element, Id, Kind, RenderElement};
use smithay::backend::renderer::gles::{ffi, GlesError, GlesFrame, GlesRenderer};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::utils::{Buffer as BufferCoords, Physical, Point, Rectangle, Scale, Size};

static FLUTTER_ELEMENT_ID: OnceLock<Id> = OnceLock::new();

/// Render element presenting a [`PresentedFrame`] from `anju-flutter`'s triple-buffered
/// offscreen FBO swapchain onto Smithay's current render target.
#[derive(Debug, Clone, Copy)]
pub struct FlutterFrameElement {
    frame: PresentedFrame,
    commit: CommitCounter,
    dst_size: Size<i32, Physical>,
}

impl FlutterFrameElement {
    /// Creates a new render element targeting the full physical output dimensions.
    #[must_use]
    pub fn new(frame: PresentedFrame, dst_width: i32, dst_height: i32) -> Self {
        Self {
            frame,
            commit: commit_counter_for_sequence(frame.sequence),
            dst_size: Size::from((dst_width.max(1), dst_height.max(1))),
        }
    }
}

/// Converts a monotonically increasing frame sequence into a distinct [`CommitCounter`].
fn commit_counter_for_sequence(sequence: u64) -> CommitCounter {
    // Store the counter in a thread-local synced to `sequence` so every increment produces a
    // distinct `CommitCounter` in O(1) time without looping `sequence` times.
    use std::cell::RefCell;
    thread_local! {
        static LAST: RefCell<(u64, CommitCounter)> = RefCell::new((0, CommitCounter::default()));
    }
    LAST.with(|cell| {
        let mut guard = cell.borrow_mut();
        if guard.0 != sequence {
            guard.0 = sequence;
            guard.1.increment();
        }
        guard.1
    })
}

impl Element for FlutterFrameElement {
    fn id(&self) -> &Id {
        FLUTTER_ELEMENT_ID.get_or_init(Id::new)
    }

    fn current_commit(&self) -> CommitCounter {
        self.commit
    }

    fn src(&self) -> Rectangle<f64, BufferCoords> {
        Rectangle::from_size((f64::from(self.frame.width), f64::from(self.frame.height)).into())
    }

    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        Rectangle::new(Point::from((0, 0)), self.dst_size)
    }

    fn opaque_regions(
        &self,
        _scale: Scale<f64>,
    ) -> smithay::backend::renderer::utils::OpaqueRegions<i32, Physical> {
        smithay::backend::renderer::utils::OpaqueRegions::from_slice(&[Rectangle::new(
            Point::from((0, 0)),
            self.dst_size,
        )])
    }

    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl RenderElement<GlesRenderer> for FlutterFrameElement {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        _src: Rectangle<f64, BufferCoords>,
        dst: Rectangle<i32, Physical>,
        _damage: &[Rectangle<i32, Physical>],
        _opaque_regions: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        if self.frame.texture_id == 0 || self.frame.width <= 0 || self.frame.height <= 0 {
            return Ok(());
        }

        let src_w = self.frame.width;
        let src_h = self.frame.height;
        let dst_x0 = dst.loc.x;
        let dst_y0 = dst.loc.y;
        let dst_x1 = dst.loc.x + dst.size.w;
        let dst_y1 = dst.loc.y + dst.size.h;
        let tex_id = self.frame.texture_id;

        frame.with_context(|gl| {
            // SAFETY: `GlesFrame::with_context` guarantees Smithay's primary GLES context is
            // current with the target framebuffer bound as `DRAW_FRAMEBUFFER`. We attach
            // Flutter's pinned swapchain texture to a temporary `READ_FRAMEBUFFER`, blit it,
            // restore bindings, and delete ONLY our temporary FBO (never Flutter's texture).
            unsafe {
                let mut draw_fbo: ffi::types::GLint = 0;
                let mut prev_read_fbo: ffi::types::GLint = 0;
                gl.GetIntegerv(ffi::DRAW_FRAMEBUFFER_BINDING, &mut draw_fbo);
                gl.GetIntegerv(ffi::READ_FRAMEBUFFER_BINDING, &mut prev_read_fbo);

                let mut read_fbo: ffi::types::GLuint = 0;
                gl.GenFramebuffers(1, &mut read_fbo);
                gl.BindFramebuffer(ffi::READ_FRAMEBUFFER, read_fbo);
                gl.FramebufferTexture2D(
                    ffi::READ_FRAMEBUFFER,
                    ffi::COLOR_ATTACHMENT0,
                    ffi::TEXTURE_2D,
                    tex_id,
                    0,
                );

                if gl.CheckFramebufferStatus(ffi::READ_FRAMEBUFFER) == ffi::FRAMEBUFFER_COMPLETE {
                    let scissor_was_enabled = gl.IsEnabled(ffi::SCISSOR_TEST) != 0;
                    if scissor_was_enabled {
                        gl.Disable(ffi::SCISSOR_TEST);
                    }
                    // Flutter renders into an OpenGL FBO with origin at bottom-left (row 0 = taskbar).
                    // - Default window FBO (`draw_fbo == 0`, Winit) also uses bottom-left origin -> direct blit.
                    // - Offscreen GBM scanout FBO (`draw_fbo != 0`, DRM/KMS) scans out row 0 at top -> flip Y.
                    let (sy0, sy1) = if draw_fbo == 0 {
                        (0, src_h)
                    } else {
                        (src_h, 0)
                    };
                    gl.BlitFramebuffer(
                        0,
                        sy0,
                        src_w,
                        sy1,
                        dst_x0,
                        dst_y0,
                        dst_x1,
                        dst_y1,
                        ffi::COLOR_BUFFER_BIT,
                        ffi::LINEAR,
                    );
                    if scissor_was_enabled {
                        gl.Enable(ffi::SCISSOR_TEST);
                    }
                }

                gl.BindFramebuffer(ffi::READ_FRAMEBUFFER, prev_read_fbo as ffi::types::GLuint);
                gl.DeleteFramebuffers(1, &read_fbo);
            }
        })?;

        Ok(())
    }
}
