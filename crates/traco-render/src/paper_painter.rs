use tiny_skia::{
    FillRule, FilterQuality, Paint, PathBuilder, Pattern, Pixmap, PixmapMut, Rect, SpreadMode,
    Stroke as SkiaStroke, Transform,
};
use traco_core::doc::{PageSpec, PaperType};

use crate::argb_to_color;

/// Pintor de fundo de página (4 tons, grão procedural 256×256 e 14 modelos de folha),
/// espelhando `PaperPainter` em `render/SceneRenderer.kt`.
pub struct PaperPainter {
    grain_tile: Pixmap,
}

impl Default for PaperPainter {
    fn default() -> Self {
        Self::new()
    }
}

impl PaperPainter {
    pub fn new() -> Self {
        Self {
            grain_tile: build_paper_grain_tile(),
        }
    }

    pub const fn desk_color(dark: bool) -> u32 {
        if dark {
            0xFF0E0F12
        } else {
            0xFFDDDAD3
        }
    }

    pub const fn paper_color(tone: i32) -> u32 {
        match tone {
            0 => 0xFFFFFFFF, // Branco
            1 => 0xFFFBF8F1, // Marfim
            2 => 0xFFF0E9DB, // Reciclado
            3 => 0xFF16181E, // Escuro
            _ => 0xFFFFFFFF,
        }
    }

    /// Desenha folha em coordenadas de tela (usando `left, top, scale` da câmera).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_screen(
        &self,
        pixmap: &mut PixmapMut<'_>,
        spec: PageSpec,
        left: f32,
        top: f32,
        scale: f32,
        tone: i32,
        grain: bool,
        draw_chrome: bool,
    ) {
        let w = spec.width * scale;
        let h = spec.height * scale;
        let right = left + w;
        let bottom = top + h;
        let is_dark = tone == 3;

        if draw_chrome {
            if let Some(sh) = Rect::from_xywh(left + 2.0, top + 4.0, w, h) {
                let mut sp = Paint::default();
                sp.set_color(argb_to_color(0x24000000));
                pixmap.fill_rect(sh, &sp, Transform::identity(), None);
            }
        }

        if let Some(page_rect) = Rect::from_xywh(left, top, w, h) {
            let mut bg = Paint::default();
            bg.set_color(argb_to_color(Self::paper_color(tone)));
            pixmap.fill_rect(page_rect, &bg, Transform::identity(), None);

            if grain && !is_dark {
                let g_scale = scale.clamp(0.5, 3.0);
                let mut gp = Paint {
                    anti_alias: false,
                    ..Paint::default()
                };
                gp.shader = Pattern::new(
                    self.grain_tile.as_ref(),
                    SpreadMode::Repeat,
                    FilterQuality::Bilinear,
                    1.0,
                    Transform::from_scale(g_scale, g_scale).post_translate(left, top),
                );
                pixmap.fill_rect(page_rect, &gp, Transform::identity(), None);
            }
        }

        self.draw_template(pixmap, spec, left, top, right, bottom, scale, is_dark);

        if draw_chrome {
            if let Some(border_rect) = Rect::from_xywh(left, top, w, h) {
                let mut bp = Paint::default();
                bp.set_color(argb_to_color(if is_dark { 0xFF2A2E39 } else { 0x1E000000 }));
                let pb = PathBuilder::from_rect(border_rect);
                pixmap.stroke_path(
                    &pb,
                    &bp,
                    &SkiaStroke {
                        width: 1.0,
                        ..SkiaStroke::default()
                    },
                    Transform::identity(),
                    None,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_template(
        &self,
        pixmap: &mut PixmapMut<'_>,
        spec: PageSpec,
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        scale: f32,
        is_dark: bool,
    ) {
        let mut line_paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        line_paint.set_color(argb_to_color(if is_dark {
            0xFF292E3A
        } else {
            0xFFD2DAE5
        }));
        let line_stroke = SkiaStroke {
            width: 1.2 * scale.clamp(0.8, 1.5),
            ..SkiaStroke::default()
        };

        let mut fine_paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        fine_paint.set_color(argb_to_color(if is_dark {
            0xFF1F232D
        } else {
            0xFFE6ECF3
        }));
        let fine_stroke = SkiaStroke {
            width: 0.8 * scale.clamp(0.7, 1.2),
            ..SkiaStroke::default()
        };

        let mut margin_paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        margin_paint.set_color(argb_to_color(if is_dark {
            0x55EF4444
        } else {
            0x38E05252
        }));
        let margin_stroke = SkiaStroke {
            width: 1.4 * scale.clamp(0.8, 1.6),
            ..SkiaStroke::default()
        };

        let mut dot_paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        dot_paint.set_color(argb_to_color(if is_dark {
            0xFF394050
        } else {
            0xFFB5BFCE
        }));

        match spec.paper {
            PaperType::Blank => {}
            PaperType::Lined => {
                draw_ruled(pixmap, left, top, right, bottom, scale, 80.0, 0.0, &line_paint, &line_stroke, &margin_paint, &margin_stroke);
            }
            PaperType::LinedNarrow => {
                draw_ruled(pixmap, left, top, right, bottom, scale, 60.0, 0.0, &line_paint, &line_stroke, &margin_paint, &margin_stroke);
            }
            PaperType::LinedWide => {
                draw_ruled(pixmap, left, top, right, bottom, scale, 105.0, 0.0, &line_paint, &line_stroke, &margin_paint, &margin_stroke);
            }
            PaperType::LinedMargin => {
                draw_ruled(pixmap, left, top, right, bottom, scale, 80.0, 260.0, &line_paint, &line_stroke, &margin_paint, &margin_stroke);
            }
            PaperType::TwoColumn => {
                let step = 80.0 * scale;
                if step < 6.0 {
                    return;
                }
                let header_y = top + 240.0 * scale;
                let mid_x = (left + right) * 0.5;
                let half_gap = 45.0 * scale;
                let outer = 110.0 * scale;
                let mut pb = PathBuilder::new();
                pb.move_to(left + outer, header_y);
                pb.line_to(right - outer, header_y);
                pb.move_to(mid_x, header_y);
                pb.line_to(mid_x, bottom - outer);
                let mut y = header_y + step;
                while y < bottom - outer {
                    pb.move_to(left + outer, y);
                    pb.line_to(mid_x - half_gap, y);
                    pb.move_to(mid_x + half_gap, y);
                    pb.line_to(right - outer, y);
                    y += step;
                }
                if let Some(p) = pb.finish() {
                    pixmap.stroke_path(&p, &line_paint, &line_stroke, Transform::identity(), None);
                }
            }
            PaperType::Planner => {
                let step = 85.0 * scale;
                if step < 7.0 {
                    return;
                }
                let header_y = top + 250.0 * scale;
                let box_x = left + 180.0 * scale;
                let box_r = (16.0 * scale).max(3.0);
                let line_start = left + 260.0 * scale;
                let line_end = right - 120.0 * scale;
                let mut pb = PathBuilder::new();
                pb.move_to(left + 120.0 * scale, header_y);
                pb.line_to(line_end, header_y);
                let mut y = header_y + step;
                while y < bottom - 120.0 * scale {
                    if let Some(r) = Rect::from_xywh(box_x - box_r, y - box_r * 1.4, box_r * 2.0, box_r * 2.0) {
                        pb.push_rect(r);
                    }
                    pb.move_to(line_start, y);
                    pb.line_to(line_end, y);
                    y += step;
                }
                if let Some(p) = pb.finish() {
                    pixmap.stroke_path(&p, &line_paint, &line_stroke, Transform::identity(), None);
                }
            }
            PaperType::Cornell => {
                let step = PageSpec::LINE_SPACING * scale;
                if step < 6.0 {
                    return;
                }
                let header_y = top + 260.0 * scale;
                let footer_y = bottom - 420.0 * scale;
                let cue_x = left + spec.width * 0.28 * scale;
                let mut pb = PathBuilder::new();
                let mut y = header_y + step;
                while y < footer_y {
                    pb.move_to(cue_x, y);
                    pb.line_to(right, y);
                    y += step;
                }
                if let Some(p) = pb.finish() {
                    pixmap.stroke_path(&p, &line_paint, &line_stroke, Transform::identity(), None);
                }
                let mut mp = PathBuilder::new();
                mp.move_to(left, header_y);
                mp.line_to(right, header_y);
                mp.move_to(left, footer_y);
                mp.line_to(right, footer_y);
                mp.move_to(cue_x, header_y);
                mp.line_to(cue_x, footer_y);
                if let Some(p) = mp.finish() {
                    pixmap.stroke_path(&p, &margin_paint, &margin_stroke, Transform::identity(), None);
                }
            }
            PaperType::Grid => {
                let step = PageSpec::GRID_SPACING * scale;
                if step < 5.0 {
                    return;
                }
                let mut pb = PathBuilder::new();
                let mut x = left + step;
                while x < right {
                    pb.move_to(x, top);
                    pb.line_to(x, bottom);
                    x += step;
                }
                let mut y = top + step;
                while y < bottom {
                    pb.move_to(left, y);
                    pb.line_to(right, y);
                    y += step;
                }
                if let Some(p) = pb.finish() {
                    pixmap.stroke_path(&p, &line_paint, &line_stroke, Transform::identity(), None);
                }
            }
            PaperType::Millimeter => {
                let fine_step = 10.0 * scale;
                let major_step = 100.0 * scale;
                if fine_step >= 4.5 {
                    let mut pb = PathBuilder::new();
                    let mut x = left + fine_step;
                    while x < right {
                        pb.move_to(x, top);
                        pb.line_to(x, bottom);
                        x += fine_step;
                    }
                    let mut y = top + fine_step;
                    while y < bottom {
                        pb.move_to(left, y);
                        pb.line_to(right, y);
                        y += fine_step;
                    }
                    if let Some(p) = pb.finish() {
                        pixmap.stroke_path(&p, &fine_paint, &fine_stroke, Transform::identity(), None);
                    }
                }
                if major_step >= 6.0 {
                    let mut pb = PathBuilder::new();
                    let mut x = left + major_step;
                    while x < right {
                        pb.move_to(x, top);
                        pb.line_to(x, bottom);
                        x += major_step;
                    }
                    let mut y = top + major_step;
                    while y < bottom {
                        pb.move_to(left, y);
                        pb.line_to(right, y);
                        y += major_step;
                    }
                    if let Some(p) = pb.finish() {
                        pixmap.stroke_path(&p, &line_paint, &line_stroke, Transform::identity(), None);
                    }
                }
            }
            PaperType::Dotted => {
                let step = PageSpec::GRID_SPACING * scale;
                if step < 7.0 {
                    return;
                }
                let r = (1.1 * scale).clamp(1.1, 2.6);
                let mut pb = PathBuilder::new();
                let mut y = top + step;
                while y < bottom {
                    let mut x = left + step;
                    while x < right {
                        pb.push_circle(x, y, r);
                        x += step;
                    }
                    y += step;
                }
                if let Some(p) = pb.finish() {
                    pixmap.fill_path(&p, &dot_paint, FillRule::Winding, Transform::identity(), None);
                }
            }
            PaperType::Isometric => {
                let side = 70.0 * scale;
                let row_h = side * 0.866_025_4;
                if row_h < 7.0 {
                    return;
                }
                let mut pb = PathBuilder::new();
                // Linhas horizontais
                let mut y = top + row_h;
                while y < bottom {
                    pb.move_to(left, y);
                    pb.line_to(right, y);
                    y += row_h;
                }
                // Diagonais 60° e 120°
                let h = bottom - top;
                let dx_span = h / 1.732_050_8;
                let mut x = left - dx_span;
                while x < right + dx_span {
                    pb.move_to(x, top);
                    pb.line_to(x + dx_span, bottom);
                    pb.move_to(x, bottom);
                    pb.line_to(x + dx_span, top);
                    x += side;
                }
                if let Some(p) = pb.finish() {
                    pixmap.stroke_path(&p, &fine_paint, &fine_stroke, Transform::identity(), None);
                }
            }
            PaperType::Hexagonal => {
                let rad = 46.0 * scale;
                if rad < 6.0 {
                    return;
                }
                let dx = 1.5 * rad;
                let dy = 1.732_050_8 * rad;
                let mut pb = PathBuilder::new();
                let mut col = 0usize;
                let mut cx = left + rad;
                while cx < right + rad {
                    let y_off = if col % 2 == 1 { dy * 0.5 } else { 0.0 };
                    let mut cy = top + dy * 0.5 + y_off;
                    while cy < bottom + dy {
                        for k in 0..6 {
                            let a = (k as f32) * std::f32::consts::FRAC_PI_3;
                            let px = cx + rad * a.cos();
                            let py = cy + rad * a.sin();
                            if k == 0 {
                                pb.move_to(px, py);
                            } else {
                                pb.line_to(px, py);
                            }
                        }
                        pb.close();
                        cy += dy;
                    }
                    cx += dx;
                    col += 1;
                }
                if let Some(p) = pb.finish() {
                    pixmap.stroke_path(&p, &fine_paint, &fine_stroke, Transform::identity(), None);
                }
            }
            PaperType::Music => {
                let line_gap = 22.0 * scale;
                if line_gap < 2.5 {
                    return;
                }
                let staff_stride = 220.0 * scale;
                let margin_x = 140.0 * scale;
                let mut pb = PathBuilder::new();
                let mut y = top + 220.0 * scale;
                while y + 4.0 * line_gap < bottom - 160.0 * scale {
                    for k in 0..5 {
                        let ly = y + k as f32 * line_gap;
                        pb.move_to(left + margin_x, ly);
                        pb.line_to(right - margin_x, ly);
                    }
                    y += staff_stride;
                }
                if let Some(p) = pb.finish() {
                    pixmap.stroke_path(&p, &line_paint, &line_stroke, Transform::identity(), None);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ruled(
    pixmap: &mut PixmapMut<'_>,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    scale: f32,
    spacing: f32,
    left_margin_units: f32,
    line_paint: &Paint<'_>,
    line_stroke: &SkiaStroke,
    margin_paint: &Paint<'_>,
    margin_stroke: &SkiaStroke,
) {
    let step = spacing * scale;
    if step < 5.5 {
        return;
    }
    let header_y = top + (PageSpec::TOP_MARGIN - spacing * 0.6) * scale;
    let mut pb = PathBuilder::new();
    let mut y = header_y;
    while y < bottom {
        pb.move_to(left, y);
        pb.line_to(right, y);
        y += step;
    }
    if let Some(p) = pb.finish() {
        pixmap.stroke_path(&p, line_paint, line_stroke, Transform::identity(), None);
    }
    if left_margin_units > 0.0 {
        let mx = left + left_margin_units * scale;
        let mut mp = PathBuilder::new();
        mp.move_to(mx, top);
        mp.line_to(mx, bottom);
        if let Some(p) = mp.finish() {
            pixmap.stroke_path(&p, margin_paint, margin_stroke, Transform::identity(), None);
        }
    }
}

/// Gera grão de papel 256×256 procedural (`0xFF5A4A32`), espelhando `grainShader` em `SceneRenderer.kt`.
fn build_paper_grain_tile() -> Pixmap {
    let mut pm = Pixmap::new(256, 256).expect("256x256");
    let mut seed: u64 = 11;
    let mut next_f32 = || -> f32 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 40) as f32) / ((1u64 << 24) as f32)
    };
    let mut grid = [[0.0_f32; 17]; 17];
    for row in &mut grid {
        for cell in row.iter_mut() {
            *cell = next_f32();
        }
    }
    let r = 0x5A as f32 / 255.0;
    let g = 0x4A as f32 / 255.0;
    let b = 0x32 as f32 / 255.0;
    let data = pm.data_mut();
    for y in 0..256usize {
        let gy = y as f32 / 16.0;
        let y0 = gy as usize;
        let fy = gy - y0 as f32;
        for x in 0..256usize {
            let gx = x as f32 / 16.0;
            let x0 = gx as usize;
            let fx = gx - x0 as f32;
            let a = grid[y0][x0] + (grid[y0][x0 + 1] - grid[y0][x0]) * fx;
            let b0 = grid[y0 + 1][x0] + (grid[y0 + 1][x0 + 1] - grid[y0 + 1][x0]) * fx;
            let v = a + (b0 - a) * fy;
            let alpha_u8 = (8.0 + v * 14.0 + next_f32() * 12.0).clamp(0.0, 255.0) as u8;
            let af = alpha_u8 as f32 / 255.0;
            let idx = (y * 256 + x) * 4;
            data[idx] = (r * af * 255.0).round() as u8;
            data[idx + 1] = (g * af * 255.0).round() as u8;
            data[idx + 2] = (b * af * 255.0).round() as u8;
            data[idx + 3] = alpha_u8;
        }
    }
    pm
}
