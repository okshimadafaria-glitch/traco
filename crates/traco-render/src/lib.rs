pub mod exporter;
pub mod paper_painter;
pub mod pdf_source;
pub mod scene_renderer;
pub mod stroke_painter;
pub mod tile_engine;

use tiny_skia::Color;

/// Converte ARGB 32-bit (0xAARRGGBB) para `tiny_skia::Color`.
#[inline]
pub fn argb_to_color(argb: u32) -> Color {
    let a = ((argb >> 24) & 0xFF) as u8;
    let r = ((argb >> 16) & 0xFF) as u8;
    let g = ((argb >> 8) & 0xFF) as u8;
    let b = (argb & 0xFF) as u8;
    Color::from_rgba8(r, g, b, a)
}

#[inline]
pub fn argb_with_alpha(argb: u32, alpha_u8: u8) -> Color {
    let r = ((argb >> 16) & 0xFF) as u8;
    let g = ((argb >> 8) & 0xFF) as u8;
    let b = (argb & 0xFF) as u8;
    Color::from_rgba8(r, g, b, alpha_u8)
}
