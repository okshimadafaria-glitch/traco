use std::f32::consts::TAU;
use std::thread;
use std::time::Duration;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use traco_core::doc::PaperType;
use traco_core::settings::{format_clock, ClassroomTimer};
use traco_core::shapes::{ShapeFactory, ShapeKind};

use crate::icons::{paint_icon, Icon};
use crate::theme::{argb_opaque_egui, BRAND_INDIGO};

/// Logo vetorial oficial do Traço (squircle #1C1D20 + onda caligráfica branca + ponto #5B7CFF),
/// espelhando `TracoBrandLogo` em `TracoIcons.kt`.
pub fn draw_brand_logo(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let r = size * 0.27;
    p.rect_filled(rect, r, Color32::from_rgb(0x1C, 0x1D, 0x20));

    let x0 = rect.left() + size * 0.20;
    let y0 = rect.top() + size * 0.65;
    let x1 = rect.left() + size * 0.42;
    let y1 = rect.top() + size * 0.26;
    let x2 = rect.left() + size * 0.58;
    let y2 = rect.top() + size * 0.72;
    let x3 = rect.left() + size * 0.78;
    let y3 = rect.top() + size * 0.38;

    let mut pts = Vec::with_capacity(25);
    for i in 0..=24 {
        let t = i as f32 / 24.0;
        let u = 1.0 - t;
        let x = u * u * u * x0 + 3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t * x3;
        let y = u * u * u * y0 + 3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t * y3;
        pts.push(Pos2::new(x, y));
    }
    p.add(egui::Shape::line(
        pts,
        Stroke::new((size * 0.088).max(1.8), Color32::WHITE),
    ));
    p.circle_filled(
        Pos2::new(rect.left() + size * 0.79, rect.top() + size * 0.26),
        (size * 0.062).max(1.5),
        BRAND_INDIGO,
    );
}

/// Miniatura dos 14 tipos de folha, espelhando `PaperThumb.kt`.
pub fn draw_paper_thumb(
    ui: &mut egui::Ui,
    paper: PaperType,
    size: Vec2,
    paper_color: Color32,
    is_dark: bool,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 4.0, paper_color);
    let line_col = if is_dark {
        Color32::from_rgb(0x32, 0x38, 0x48)
    } else {
        Color32::from_rgb(0x9F, 0xB3, 0xD1)
    };
    let margin_col = Color32::from_rgb(0xE7, 0x9A, 0x9A);
    let st = Stroke::new(0.8_f32, line_col);
    let l = rect.left() + 3.0;
    let r = rect.right() - 3.0;
    let t = rect.top() + 3.0;
    let b = rect.bottom() - 3.0;
    let w = r - l;
    let h = b - t;

    match paper {
        PaperType::Blank => {}
        PaperType::Lined | PaperType::LinedNarrow | PaperType::LinedWide | PaperType::LinedMargin => {
            let count = match paper {
                PaperType::LinedNarrow => 8,
                PaperType::LinedWide => 4,
                _ => 6,
            };
            for i in 1..=count {
                let y = t + h * (i as f32 / (count + 1) as f32);
                p.line_segment([Pos2::new(l, y), Pos2::new(r, y)], st);
            }
            if paper == PaperType::LinedMargin {
                let mx = l + w * 0.22;
                p.line_segment([Pos2::new(mx, t), Pos2::new(mx, b)], Stroke::new(1.0_f32, margin_col));
            }
        }
        PaperType::TwoColumn => {
            let mid = (l + r) * 0.5;
            p.line_segment([Pos2::new(mid, t + h * 0.16), Pos2::new(mid, b)], st);
            for i in 1..=5 {
                let y = t + h * (0.18 + i as f32 * 0.14);
                p.line_segment([Pos2::new(l, y), Pos2::new(mid - 2.0, y)], st);
                p.line_segment([Pos2::new(mid + 2.0, y), Pos2::new(r, y)], st);
            }
        }
        PaperType::Cornell => {
            let hy = t + h * 0.18;
            let fy = b - h * 0.18;
            let cx = l + w * 0.28;
            p.line_segment([Pos2::new(l, hy), Pos2::new(r, hy)], Stroke::new(1.0_f32, margin_col));
            p.line_segment([Pos2::new(l, fy), Pos2::new(r, fy)], Stroke::new(1.0_f32, margin_col));
            p.line_segment([Pos2::new(cx, hy), Pos2::new(cx, fy)], Stroke::new(1.0_f32, margin_col));
            for i in 1..=4 {
                let y = hy + (fy - hy) * (i as f32 / 5.0);
                p.line_segment([Pos2::new(cx, y), Pos2::new(r, y)], st);
            }
        }
        PaperType::Grid | PaperType::Millimeter => {
            let n = if paper == PaperType::Millimeter { 7 } else { 5 };
            for i in 1..n {
                let x = l + w * (i as f32 / n as f32);
                let y = t + h * (i as f32 / n as f32);
                p.line_segment([Pos2::new(x, t), Pos2::new(x, b)], st);
                p.line_segment([Pos2::new(l, y), Pos2::new(r, y)], st);
            }
        }
        PaperType::Dotted => {
            for iy in 1..=5 {
                for ix in 1..=4 {
                    let x = l + w * (ix as f32 / 5.0);
                    let y = t + h * (iy as f32 / 6.0);
                    p.circle_filled(Pos2::new(x, y), 0.9, line_col);
                }
            }
        }
        PaperType::Isometric => {
            for i in 0..4 {
                let y = t + h * (i as f32 / 3.0);
                p.line_segment([Pos2::new(l, y), Pos2::new(r, y)], st);
            }
            p.line_segment([Pos2::new(l, t), Pos2::new(r, b)], st);
            p.line_segment([Pos2::new(r, t), Pos2::new(l, b)], st);
        }
        PaperType::Hexagonal => {
            let cx = (l + r) * 0.5;
            let cy = (t + b) * 0.5;
            let rad = w.min(h) * 0.28;
            let mut pts = Vec::with_capacity(7);
            for k in 0..=6 {
                let a = k as f32 * TAU / 6.0;
                pts.push(Pos2::new(cx + rad * a.cos(), cy + rad * a.sin()));
            }
            p.add(egui::Shape::line(pts, st));
        }
        PaperType::Planner => {
            for i in 1..=4 {
                let y = t + h * (i as f32 / 5.0);
                p.rect_stroke(
                    Rect::from_center_size(Pos2::new(l + 4.0, y), Vec2::splat(4.0)),
                    1.0,
                    st,
                    egui::StrokeKind::Middle,
                );
                p.line_segment([Pos2::new(l + 9.0, y), Pos2::new(r, y)], st);
            }
        }
        PaperType::Music => {
            for staff in 0..2 {
                let base_y = t + h * (0.22 + staff as f32 * 0.46);
                for k in 0..5 {
                    let y = base_y + k as f32 * 2.5;
                    p.line_segment([Pos2::new(l, y), Pos2::new(r, y)], st);
                }
            }
        }
    }

    p.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 30)),
        egui::StrokeKind::Inside,
    );
}

/// Prévia vetorial de qualquer uma das 53 formas geométricas via `ShapeFactory`.
pub fn draw_shape_preview(ui: &mut egui::Ui, kind: ShapeKind, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let pad = size * 0.14;
    let polys = ShapeFactory::build(
        kind,
        rect.left() + pad,
        rect.top() + pad,
        rect.right() - pad,
        rect.bottom() - pad,
    );
    let p = ui.painter();
    let st = Stroke::new(1.5_f32, color);
    for poly in polys {
        let pts: Vec<Pos2> = poly
            .chunks_exact(2)
            .map(|c| Pos2::new(c[0], c[1]))
            .collect();
        if pts.len() >= 2 {
            p.add(egui::Shape::line(pts, st));
        }
    }
}

/// Roda de cores em 3 anéis HSL (24 externo, 18 médio, 12 interno, 4 neutros + 7 recentes),
/// espelhando `ColorWheelPanel` em `Toolbar.kt`.
pub fn draw_color_wheel(
    ui: &mut egui::Ui,
    current_argb: u32,
    recent: &[u32],
) -> Option<u32> {
    let mut picked: Option<u32> = None;
    let wheel_size = 248.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(wheel_size), Sense::click());
    let center = rect.center();
    let p = ui.painter();
    let click_pos = if response.clicked() {
        response.interact_pointer_pos()
    } else {
        None
    };

    let rings: &[(usize, f32, f32, f32, f32, f32)] = &[
        (24, 108.0, 8.2, 0.78, 0.52, 0.0),
        (18, 82.0, 7.2, 0.75, 0.74, 10.0),
        (12, 58.0, 6.8, 0.68, 0.32, 15.0),
    ];

    for &(count, radius, dot_r, s, l, start_deg) in rings {
        for i in 0..count {
            let deg = start_deg + (i as f32) * 360.0 / (count as f32);
            let rad = deg.to_radians();
            let pos = Pos2::new(center.x + radius * rad.cos(), center.y + radius * rad.sin());
            let argb = hsl_to_argb(deg % 360.0, s, l);
            let col = argb_opaque_egui(argb);
            p.circle_filled(pos, dot_r, col);
            if (current_argb & 0x00FF_FFFF) == (argb & 0x00FF_FFFF) {
                p.circle_stroke(pos, dot_r + 2.0, Stroke::new(2.0_f32, Color32::WHITE));
            }
            if let Some(cp) = click_pos {
                if cp.distance(pos) <= dot_r + 2.0 {
                    picked = Some(argb);
                }
            }
        }
    }

    // 4 neutros
    let neutrals: [u32; 4] = [0xFF000000, 0xFF5B6270, 0xFFC7C8CC, 0xFFFFFFFF];
    for (i, &argb) in neutrals.iter().enumerate() {
        let rad = ((i as f32) * 90.0 + 45.0).to_radians();
        let pos = Pos2::new(center.x + 34.0 * rad.cos(), center.y + 34.0 * rad.sin());
        p.circle_filled(pos, 6.2, argb_opaque_egui(argb));
        p.circle_stroke(
            pos,
            6.2,
            Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(128, 128, 128, 140)),
        );
        if let Some(cp) = click_pos {
            if cp.distance(pos) <= 8.0 {
                picked = Some(argb);
            }
        }
    }

    // Prévia central
    p.circle_filled(center, 18.0, argb_opaque_egui(current_argb));
    p.circle_stroke(center, 18.0, Stroke::new(1.5_f32, Color32::from_gray(160)));

    if !recent.is_empty() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Recentes:").small());
            for &c in recent.iter().take(7) {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                ui.painter().circle_filled(r.center(), 8.5, argb_opaque_egui(c));
                if resp.clicked() {
                    picked = Some(c);
                }
            }
        });
    }

    picked
}

/// Pílula flutuante do cronômetro de aula (`TimerBadge.kt`).
pub fn draw_timer_badge(
    ui: &mut egui::Ui,
    timer: &mut ClassroomTimer,
    now_ms: u64,
    time_s: f64,
    bg: Color32,
    fg: Color32,
    accent: Color32,
) {
    let finished = timer.is_finished();
    let pulse = if finished {
        0.45 + 0.55 * ((time_s * 6.0).sin() as f32 * 0.5 + 0.5)
    } else {
        1.0
    };
    let pill_bg = if finished {
        Color32::from_rgba_unmultiplied(0xE5, 0x48, 0x4D, (255.0 * pulse) as u8)
    } else {
        bg
    };
    let pill_fg = if finished { Color32::WHITE } else { fg };

    let frame = egui::Frame::NONE
        .fill(pill_bg)
        .corner_radius(18.0)
        .inner_margin(egui::Margin::symmetric(12, 6))
        .shadow(egui::Shadow {
            offset: [0, 4],
            blur: 10,
            spread: 0,
            color: Color32::from_black_alpha(60),
        });

    let resp = frame
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                // Arco circular de progresso 22px
                let (arc_rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                let c = arc_rect.center();
                let r = 9.0;
                ui.painter().circle_stroke(
                    c,
                    r,
                    Stroke::new(2.2_f32, pill_fg.gamma_multiply(0.25)),
                );
                if timer.is_countdown && !finished {
                    let frac = timer.progress();
                    let segs = 24;
                    let end = ((segs as f32) * frac).round() as usize;
                    if end >= 1 {
                        let pts: Vec<Pos2> = (0..=end)
                            .map(|i| {
                                let a = -std::f32::consts::FRAC_PI_2
                                    + TAU * (i as f32 / segs as f32);
                                Pos2::new(c.x + r * a.cos(), c.y + r * a.sin())
                            })
                            .collect();
                        ui.painter().add(egui::Shape::line(pts, Stroke::new(2.4_f32, accent)));
                    }
                }
                let icon = if timer.running { Icon::Pause } else { Icon::Play };
                paint_icon(
                    ui.painter(),
                    Rect::from_center_size(c, Vec2::splat(10.0)),
                    icon,
                    pill_fg,
                );

                let text = if finished {
                    "Tempo!".to_string()
                } else {
                    format_clock(timer.display_seconds())
                };
                ui.label(
                    egui::RichText::new(text)
                        .monospace()
                        .strong()
                        .size(15.0)
                        .color(pill_fg),
                );
            });
        })
        .response
        .interact(Sense::click());

    if resp.clicked() {
        timer.toggle(now_ms);
    }
    if resp.secondary_clicked() {
        timer.reset();
    }
    resp.on_hover_text("Clique: pausar/retomar · Clique direito: zerar");
}

/// 3 bipes sonoros discretos ao encerrar o cronômetro (equivalente ao ToneGenerator 3× 260ms).
pub fn play_timer_beep() {
    thread::spawn(|| {
        for i in 0..3 {
            #[cfg(windows)]
            {
                extern "system" {
                    fn Beep(dwFreq: u32, dwDuration: u32) -> i32;
                }
                unsafe {
                    Beep(880, 260);
                }
            }
            #[cfg(not(windows))]
            {
                print!("\x07");
            }
            if i < 2 {
                thread::sleep(Duration::from_millis(160));
            }
        }
    });
}

fn hsl_to_argb(h: f32, s: f32, l: f32) -> u32 {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c * 0.5;
    let (r1, g1, b1) = match h as i32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let r = ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let g = ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    let b = ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    0xFF00_0000 | (r << 16) | (g << 8) | b
}
