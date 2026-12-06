//! Crisp software pointer cursor image for DRM/KMS scanout (Nabari Anju charcoal outline
//! with soft porcelain fill so it remains legible across both Dark and Light themes).

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::memory::MemoryRenderBuffer;
use smithay::utils::Transform;

const CURSOR_SIZE: i32 = 24;

/// Builds a 24x24 crisp arrow pointer bitmap as a Smithay [`MemoryRenderBuffer`].
#[must_use]
pub fn build_default_cursor_buffer() -> MemoryRenderBuffer {
    // 24x24 minimalist geometric cursor mask: 'O' = deep plum-charcoal border (#241C2C),
    // 'F' = crisp porcelain fill (#F2EFF5), '.' = transparent.
    const BITMAP: [&str; 24] = [
        "O.......................",
        "OO......................",
        "OFO.....................",
        "OFFO....................",
        "OFFFO...................",
        "OFFFFO..................",
        "OFFFFFO.................",
        "OFFFFFFO................",
        "OFFFFFFFO...............",
        "OFFFFFFFFO..............",
        "OFFFFFFFFFO.............",
        "OFFFFFFFFFFO............",
        "OFFFFFFOOOOOO...........",
        "OFFFOFFO................",
        "OFFO.OFFO...............",
        "OFO..OFFO...............",
        "OO....OFFO..............",
        "O.....OFFO..............",
        ".......OFFO.............",
        ".......OOO..............",
        "........................",
        "........................",
        "........................",
        "........................",
    ];

    let mut pixels = vec![0_u8; (CURSOR_SIZE * CURSOR_SIZE * 4) as usize];
    for (y, row) in BITMAP.iter().enumerate() {
        for (x, ch) in row.bytes().enumerate() {
            let idx = (y * CURSOR_SIZE as usize + x) * 4;
            match ch {
                // ARGB8888 / ABGR8888 premultiplied RGBA bytes.
                b'O' => {
                    pixels[idx] = 0x24;
                    pixels[idx + 1] = 0x1C;
                    pixels[idx + 2] = 0x2C;
                    pixels[idx + 3] = 0xFF;
                }
                b'F' => {
                    pixels[idx] = 0xF2;
                    pixels[idx + 1] = 0xEF;
                    pixels[idx + 2] = 0xF5;
                    pixels[idx + 3] = 0xFF;
                }
                _ => {}
            }
        }
    }

    MemoryRenderBuffer::from_slice(
        &pixels,
        Fourcc::Abgr8888,
        (CURSOR_SIZE, CURSOR_SIZE),
        1,
        Transform::Normal,
        None,
    )
}
