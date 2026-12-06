//! Captures the presented Flutter OpenGL output texture to a PNG file for automated
//! visual verification (`--screenshot <path>`).

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

use anju_flutter::PresentedFrame;
use anyhow::{anyhow, Context, Result};
use smithay::backend::renderer::gles::{ffi, GlesRenderer};
use tracing::info;

/// Reads back `frame.texture_id` from Smithay's shared GLES context and writes a top-down RGBA PNG.
pub fn capture_presented_frame_png(
    renderer: &mut GlesRenderer,
    frame: PresentedFrame,
    output_path: &Path,
) -> Result<()> {
    if frame.texture_id == 0 || frame.width <= 0 || frame.height <= 0 {
        return Err(anyhow!("cannot capture invalid presented frame: {frame:?}"));
    }

    let width = frame.width as usize;
    let height = frame.height as usize;
    let mut bottom_up = vec![0_u8; width * height * 4];

    renderer
        .with_context(|gl| {
            // SAFETY: `with_context` binds Smithay's GLES context; scratch FBO is created,
            // read with `glReadPixels`, previous FBO restored, and scratch FBO deleted cleanly.
            unsafe {
                let mut prev_fbo: ffi::types::GLint = 0;
                gl.GetIntegerv(ffi::FRAMEBUFFER_BINDING, &mut prev_fbo);

                let mut scratch_fbo: ffi::types::GLuint = 0;
                gl.GenFramebuffers(1, &mut scratch_fbo);
                gl.BindFramebuffer(ffi::FRAMEBUFFER, scratch_fbo);
                gl.FramebufferTexture2D(
                    ffi::FRAMEBUFFER,
                    ffi::COLOR_ATTACHMENT0,
                    ffi::TEXTURE_2D,
                    frame.texture_id,
                    0,
                );

                let status = gl.CheckFramebufferStatus(ffi::FRAMEBUFFER);
                if status == ffi::FRAMEBUFFER_COMPLETE {
                    gl.PixelStorei(ffi::PACK_ALIGNMENT, 1);
                    gl.ReadPixels(
                        0,
                        0,
                        frame.width,
                        frame.height,
                        ffi::RGBA,
                        ffi::UNSIGNED_BYTE,
                        bottom_up.as_mut_ptr().cast(),
                    );
                }

                gl.BindFramebuffer(ffi::FRAMEBUFFER, prev_fbo as ffi::types::GLuint);
                gl.DeleteFramebuffers(1, &scratch_fbo);
            }
        })
        .map_err(|err| anyhow!("GLES context error while capturing screenshot: {err:?}"))?;

    // OpenGL FBO origin is bottom-left; flip rows into standard top-down PNG layout.
    let row_bytes = width * 4;
    let mut top_down = vec![0_u8; bottom_up.len()];
    for y in 0..height {
        let src_row = (height - 1 - y) * row_bytes;
        let dst_row = y * row_bytes;
        top_down[dst_row..dst_row + row_bytes]
            .copy_from_slice(&bottom_up[src_row..src_row + row_bytes]);
    }

    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).with_context(|| {
                format!("failed to create screenshot directory {}", parent.display())
            })?;
        }
    }

    let tmp_path = output_path.with_extension("png.tmp");
    let file = File::create(&tmp_path)
        .with_context(|| format!("failed to create {}", tmp_path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .context("failed to write PNG header")?;
    writer
        .write_image_data(&top_down)
        .context("failed to write PNG pixel data")?;
    drop(writer);

    fs::rename(&tmp_path, output_path).with_context(|| {
        format!(
            "failed to rename screenshot {} -> {}",
            tmp_path.display(),
            output_path.display()
        )
    })?;

    info!(
        path = %output_path.display(),
        width,
        height,
        seq = frame.sequence,
        "captured compositor screenshot PNG"
    );
    Ok(())
}
