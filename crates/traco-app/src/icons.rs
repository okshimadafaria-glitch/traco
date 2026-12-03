use std::f32::consts::{FRAC_PI_2, PI, TAU};

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use traco_core::model::PenType;

const INV_SQRT2: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Sistema de ícones vetoriais portado 1:1 de `TracoIcons.kt` (grade 24×24,
/// instrumentos de escrita no eixo diagonal exato de 45°).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Icon {
    Library,
    Undo,
    Redo,
    PenFountain,
    PenBallpoint,
    PenBrush,
    PenPencil,
    PenFineliner,
    Highlighter,
    Eraser,
    Lasso,
    LassoRect,
    Shapes,
    Text,
    Image,
    Laser,
    Hand,
    ScreenView,
    AddPage,
    Export,
    Fullscreen,
    ExitFullscreen,
    More,
    Settings,
    Timer,
    Folder,
    Search,
    Trash,
    Star,
    Pdf,
    QuickNote,
    ColorWheel,
    Play,
    Pause,
    Paste,
    DashSolid,
    DashDashed,
    DashDotted,
}

impl Icon {
    pub fn for_pen(pen: PenType) -> Self {
        match pen {
            PenType::Fountain => Self::PenFountain,
            PenType::Ballpoint => Self::PenBallpoint,
            PenType::Brush => Self::PenBrush,
            PenType::Pencil => Self::PenPencil,
            PenType::Fineliner => Self::PenFineliner,
            PenType::Highlighter => Self::Highlighter,
        }
    }
}

/// Converte coordenadas paramétricas 45° de `TracoIcons.kt`:
/// `s` ao longo da caneta (-12 ponta, +12 topo), `t` perpendicular.
#[inline]
fn st_xy(s: f32, t: f32) -> (f32, f32) {
    (12.0 + INV_SQRT2 * (s - t), 12.0 - INV_SQRT2 * (s + t))
}

fn quad_pts(p0: Pos2, p1: Pos2, p2: Pos2, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            Pos2::new(
                u * u * p0.x + 2.0 * u * t * p1.x + t * t * p2.x,
                u * u * p0.y + 2.0 * u * t * p1.y + t * t * p2.y,
            )
        })
        .collect()
}

fn cubic_pts(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, steps: usize) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let u = 1.0 - t;
            Pos2::new(
                u * u * u * p0.x + 3.0 * u * u * t * p1.x + 3.0 * u * t * t * p2.x + t * t * t * p3.x,
                u * u * u * p0.y + 3.0 * u * u * t * p1.y + 3.0 * u * t * t * p2.y + t * t * t * p3.y,
            )
        })
        .collect()
}

fn arc_pts(cx: f32, cy: f32, r: f32, a0: f32, a1: f32, steps: usize, map: &impl Fn(f32, f32) -> Pos2) -> Vec<Pos2> {
    (0..=steps)
        .map(|i| {
            let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
            map(cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

/// Desenha o ícone vetorial exato de `TracoIcons.kt` centrado em `rect` (grade 24×24).
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let sc = rect.width().min(rect.height()) / 24.0;
    let ox = rect.center().x - 12.0 * sc;
    let oy = rect.center().y - 12.0 * sc;
    let pt = |x: f32, y: f32| Pos2::new(ox + x * sc, oy + y * sc);
    let pst = |s: f32, t: f32| {
        let (x, y) = st_xy(s, t);
        pt(x, y)
    };

    let bold = Stroke::new((1.72 * sc).max(1.25), color);
    let line = Stroke::new((1.55 * sc).max(1.15), color);
    let fine = Stroke::new((1.28 * sc).max(1.0), color);
    let tint_fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 36);
    let tint_st = Stroke::new((1.65 * sc).max(1.2), color);

    let draw_poly = |pts: &[(f32, f32)], closed: bool, stroke: Stroke| {
        let mut v: Vec<Pos2> = pts.iter().map(|&(x, y)| pt(x, y)).collect();
        if closed && !v.is_empty() {
            v.push(v[0]);
        }
        painter.add(Shape::line(v, stroke));
    };

    let draw_st_poly = |pts: &[(f32, f32)], closed: bool, stroke: Stroke| {
        let mut v: Vec<Pos2> = pts.iter().map(|&(s, t)| pst(s, t)).collect();
        if closed && !v.is_empty() {
            v.push(v[0]);
        }
        painter.add(Shape::line(v, stroke));
    };

    let draw_st_tint = |pts: &[(f32, f32)]| {
        let v: Vec<Pos2> = pts.iter().map(|&(s, t)| pst(s, t)).collect();
        painter.add(Shape::convex_polygon(v, tint_fill, tint_st));
    };

    match icon {
        // 1. Caneta Tinteiro (`TracoIcons.Fountain`)
        Icon::PenFountain => {
            // Corpo superior com topo semiesférico
            let mut body = vec![pst(1.9, 2.55), pst(8.4, 2.45)];
            for i in 1..=10 {
                let a = FRAC_PI_2 - PI * (i as f32 / 10.0);
                body.push(pst(8.4 + 2.45 * a.cos(), 2.45 * a.sin()));
            }
            body.push(pst(1.9, -2.55));
            painter.add(Shape::line(body, bold));
            // Colarinho duplo com tint
            draw_st_tint(&[(-0.2, 2.95), (1.9, 2.95), (1.9, -2.95), (-0.2, -2.95)]);
            // Pena clássica de ombros largos
            draw_st_poly(
                &[
                    (-0.2, 2.35),
                    (-3.1, 4.25),
                    (-11.2, 0.25),
                    (-11.2, -0.25),
                    (-3.1, -4.25),
                    (-0.2, -2.35),
                ],
                true,
                bold,
            );
            // Furo de respiro central + fenda até a ponta
            painter.circle_filled(pst(-4.2, 0.0), 1.32 * sc, color);
            painter.line_segment([pst(-11.1, 0.0), pst(-4.2, 0.0)], fine);
        }

        // 2. Caneta Esferográfica (`TracoIcons.Ballpoint`)
        Icon::PenBallpoint => {
            // Botão de clique superior
            let mut btn = vec![pst(9.1, 1.10), pst(10.8, 1.10)];
            for i in 1..=8 {
                let a = FRAC_PI_2 - PI * (i as f32 / 8.0);
                btn.push(pst(10.8 + 1.10 * a.cos(), 1.10 * a.sin()));
            }
            btn.push(pst(9.1, -1.10));
            painter.add(Shape::line(btn, line));
            // Corpo cilíndrico + domo + ponteira cônica
            let mut body = vec![pst(-6.2, 2.05), pst(7.2, 2.05)];
            for i in 1..=10 {
                let a = FRAC_PI_2 - PI * (i as f32 / 10.0);
                body.push(pst(7.2 + 2.05 * a.cos(), 2.05 * a.sin()));
            }
            body.extend_from_slice(&[
                pst(-6.2, -2.05),
                pst(-10.5, -0.35),
                pst(-10.5, 0.35),
                pst(-6.2, 2.05),
            ]);
            painter.add(Shape::line(body, bold));
            painter.line_segment([pst(3.6, 2.05), pst(3.6, -2.05)], fine);
            painter.line_segment([pst(-6.2, 2.05), pst(-6.2, -2.05)], fine);
            // Clipe lateral curvo
            let mut clip = quad_pts(pst(7.6, 1.95), pst(6.8, 3.55), pst(5.0, 3.55), 6);
            clip.push(pst(0.6, 3.55));
            painter.add(Shape::line(clip, line));
            // Ponta
            painter.line_segment([pst(-10.5, 0.0), pst(-11.5, 0.0)], bold);
        }

        // 3. Caneta Pincel (`TracoIcons.Brush`)
        Icon::PenBrush => {
            let mut handle = quad_pts(pst(-1.5, 2.10), pst(5.2, 2.25), pst(10.7, 0.85), 8);
            for i in 1..=6 {
                let a = FRAC_PI_2 - PI * (i as f32 / 6.0);
                handle.push(pst(10.7 + 0.85 * a.cos(), 0.85 * a.sin()));
            }
            handle.extend(quad_pts(pst(10.7, -0.85), pst(5.2, -2.25), pst(-1.5, -2.10), 8));
            painter.add(Shape::line(handle, bold));
            // Virola trapezoidal
            draw_st_tint(&[(-1.5, 2.10), (-4.5, 1.50), (-4.5, -1.50), (-1.5, -2.10)]);
            // Ponta de pincel em gota
            let mut tip = cubic_pts(
                pst(-4.5, 1.50),
                pst(-6.3, 2.65),
                pst(-8.6, 2.15),
                pst(-11.5, 0.0),
                10,
            );
            tip.extend(cubic_pts(
                pst(-11.5, 0.0),
                pst(-8.6, -2.15),
                pst(-6.3, -2.65),
                pst(-4.5, -1.50),
                10,
            ));
            tip.push(pst(-4.5, 1.50));
            painter.add(Shape::line(tip, bold));
        }

        // 4. Lápis (`TracoIcons.Pencil`)
        Icon::PenPencil => {
            let mut body = vec![pst(-5.5, 2.62), pst(9.6, 2.62)];
            body.extend(quad_pts(pst(9.6, 2.62), pst(11.1, 2.62), pst(11.1, 1.15), 5));
            body.push(pst(11.1, -1.15));
            body.extend(quad_pts(pst(11.1, -1.15), pst(11.1, -2.62), pst(9.6, -2.62), 5));
            body.extend_from_slice(&[pst(-5.5, -2.62), pst(-11.4, 0.0), pst(-5.5, 2.62)]);
            painter.add(Shape::line(body, bold));
            painter.line_segment([pst(8.0, 2.62), pst(8.0, -2.62)], line);
            painter.line_segment([pst(5.8, 2.62), pst(5.8, -2.62)], line);
            painter.line_segment([pst(-5.5, 0.90), pst(5.8, 0.90)], fine);
            painter.line_segment([pst(-5.5, -0.90), pst(5.8, -0.90)], fine);
            painter.line_segment([pst(-5.5, 2.62), pst(-5.5, -2.62)], line);
            painter.line_segment([pst(-9.1, 1.02), pst(-9.1, -1.02)], line);
        }

        // 5. Caneta Técnica (`TracoIcons.Fineliner`)
        Icon::PenFineliner => {
            let mut cap = vec![pst(9.0, 1.58), pst(10.5, 1.58)];
            cap.extend(quad_pts(pst(10.5, 1.58), pst(11.3, 1.58), pst(11.3, 0.75), 4));
            cap.push(pst(11.3, -0.75));
            cap.extend(quad_pts(pst(11.3, -0.75), pst(11.3, -1.58), pst(10.5, -1.58), 4));
            cap.push(pst(9.0, -1.58));
            painter.add(Shape::line(cap, line));
            draw_st_poly(
                &[
                    (-4.8, 2.02),
                    (9.0, 2.02),
                    (9.0, -2.02),
                    (-4.8, -2.02),
                    (-8.0, -1.02),
                    (-8.0, 1.02),
                ],
                true,
                bold,
            );
            painter.line_segment([pst(8.8, -0.58), pst(1.8, -0.58)], fine);
            painter.line_segment([pst(-3.2, 2.02), pst(-3.2, -2.02)], fine);
            painter.line_segment([pst(-4.8, 2.02), pst(-4.8, -2.02)], fine);
            draw_st_poly(&[(-8.0, 0.82), (-9.6, 0.65), (-9.6, -0.65), (-8.0, -0.82)], true, line);
            painter.line_segment([pst(-9.6, 0.0), pst(-11.6, 0.0)], bold);
        }

        // 6. Marcador de Texto (`TracoIcons.Highlighter`)
        Icon::Highlighter => {
            let mut body = vec![pst(-3.3, 3.35), pst(9.3, 2.75)];
            body.extend(quad_pts(pst(9.3, 2.75), pst(11.0, 2.70), pst(11.0, 1.10), 5));
            body.push(pst(11.0, -1.10));
            body.extend(quad_pts(pst(11.0, -1.10), pst(11.0, -2.70), pst(9.3, -2.75), 5));
            body.extend_from_slice(&[pst(-3.3, -3.35), pst(-3.3, 3.35)]);
            painter.add(Shape::line(body, bold));
            // Pescoço acinturado
            let mut neck = quad_pts(pst(-3.3, 3.15), pst(-5.6, 2.15), pst(-7.3, 1.68), 6);
            neck.push(pst(-7.3, -1.68));
            neck.extend(quad_pts(pst(-7.3, -1.68), pst(-5.6, -2.15), pst(-3.3, -3.15), 6));
            painter.add(Shape::line(neck, bold));
            // Ponta chanfrada oblíqua com tint
            draw_st_tint(&[(-7.3, 1.48), (-11.3, 1.18), (-10.0, -1.55), (-7.3, -1.48)]);
        }

        // Borracha (`TracoIcons.Eraser`)
        Icon::Eraser => {
            draw_poly(&[(14.6, 4.2), (19.8, 9.4), (12.6, 16.6), (9.8, 19.4), (4.8, 14.4), (11.8, 7.0)], true, line);
            painter.add(Shape::convex_polygon(
                vec![pt(14.6, 4.2), pt(19.8, 9.4), pt(15.6, 13.6), pt(10.4, 8.4)],
                tint_fill,
                line,
            ));
            painter.line_segment([pt(8.8, 10.0), pt(14.0, 15.2)], line);
            painter.line_segment([pt(11.0, 19.6), pt(19.5, 19.6)], fine);
        }

        // Formas 2x2 (`TracoIcons.Shapes`)
        Icon::Shapes => {
            draw_poly(&[(7.2, 4.2), (10.8, 10.4), (3.6, 10.4)], true, line);
            let curve = cubic_pts(pt(14.2, 9.8), pt(14.2, 6.8), pt(16.2, 5.2), pt(19.6, 5.2), 8);
            painter.add(Shape::line(curve, line));
            draw_poly(&[(17.4, 3.4), (19.8, 5.2), (17.4, 7.0)], false, line);
            painter.circle_stroke(pt(7.2, 16.8), 3.3 * sc, line);
            painter.rect(
                Rect::from_min_size(pt(13.8, 13.5), Vec2::splat(6.6 * sc)),
                1.3 * sc,
                tint_fill,
                tint_st,
                egui::StrokeKind::Middle,
            );
        }

        // Laço (`TracoIcons.Lasso`)
        Icon::Lasso => {
            draw_poly(&[(4.5, 8.5), (4.5, 6.0), (6.0, 4.5), (8.5, 4.5)], false, line);
            painter.line_segment([pt(11.2, 4.5), pt(13.4, 4.5)], line);
            draw_poly(&[(16.2, 4.5), (18.0, 4.5), (19.5, 6.0), (19.5, 8.5)], false, line);
            painter.line_segment([pt(4.5, 11.2), pt(4.5, 13.4)], line);
            draw_poly(&[(4.5, 16.2), (4.5, 18.0), (6.0, 19.5), (9.0, 19.5)], false, line);
            painter.line_segment([pt(19.5, 11.2), pt(19.5, 12.7)], line);
            painter.add(Shape::convex_polygon(
                vec![pt(12.5, 12.5), pt(19.7, 15.2), pt(16.5, 16.5), pt(15.2, 19.7)],
                tint_fill,
                tint_st,
            ));
        }

        // Seleção Retangular (`TracoIcons.LassoRect`)
        Icon::LassoRect => {
            for (x, y) in [(3.8, 3.8), (17.0, 3.8), (3.8, 17.0), (17.0, 17.0)] {
                painter.rect_stroke(
                    Rect::from_min_size(pt(x, y), Vec2::splat(3.2 * sc)),
                    0.7 * sc,
                    line,
                    egui::StrokeKind::Middle,
                );
            }
            painter.line_segment([pt(9.5, 5.4), pt(14.5, 5.4)], fine);
            painter.line_segment([pt(9.5, 18.6), pt(14.5, 18.6)], fine);
            painter.line_segment([pt(5.4, 9.5), pt(5.4, 14.5)], fine);
            painter.line_segment([pt(18.6, 9.5), pt(18.6, 14.5)], fine);
        }

        // Imagem (`TracoIcons.Image`)
        Icon::Image => {
            painter.rect_stroke(
                Rect::from_min_size(pt(3.8, 4.5), Vec2::new(16.4 * sc, 15.0 * sc)),
                2.6 * sc,
                line,
                egui::StrokeKind::Middle,
            );
            painter.circle(pt(8.6, 9.2), 1.5 * sc, tint_fill, tint_st);
            draw_poly(&[(4.2, 17.5), (9.0, 12.9), (12.5, 16.1), (15.3, 13.5), (19.8, 17.5)], false, line);
        }

        // Laser (`TracoIcons.Laser`)
        Icon::Laser => {
            painter.add(Shape::convex_polygon(
                vec![pt(10.8, 11.2), pt(12.8, 13.2), pt(6.6, 19.4), pt(4.6, 17.4)],
                tint_fill,
                tint_st,
            ));
            painter.line_segment([pt(16.8, 4.2), pt(16.8, 6.4)], fine);
            painter.line_segment([pt(16.8, 9.2), pt(16.8, 11.4)], fine);
            painter.line_segment([pt(13.3, 7.7), pt(15.5, 7.7)], fine);
            painter.line_segment([pt(18.1, 7.7), pt(20.3, 7.7)], fine);
            painter.line_segment([pt(14.5, 5.4), pt(15.7, 6.6)], fine);
            painter.line_segment([pt(17.9, 8.8), pt(19.1, 10.0)], fine);
            painter.line_segment([pt(19.1, 5.4), pt(17.9, 6.6)], fine);
            painter.line_segment([pt(15.7, 8.8), pt(14.5, 10.0)], fine);
        }

        // Mão (`TracoIcons.Hand`)
        Icon::Hand => {
            draw_poly(
                &[
                    (13.2, 4.6),
                    (15.0, 4.6),
                    (15.8, 5.6),
                    (14.2, 10.8),
                    (17.8, 11.7),
                    (19.1, 14.0),
                    (17.9, 18.0),
                    (13.9, 21.0),
                    (10.0, 21.0),
                    (6.4, 18.9),
                    (4.5, 15.6),
                    (6.7, 14.0),
                    (8.5, 15.0),
                    (11.2, 5.6),
                ],
                true,
                line,
            );
        }

        // Biblioteca (`TracoIcons.Library`)
        Icon::Library => {
            painter.rect_stroke(
                Rect::from_min_size(pt(3.2, 4.8), Vec2::new(17.6 * sc, 14.4 * sc)),
                2.4 * sc,
                line,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([pt(8.8, 4.8), pt(8.8, 19.2)], line);
            painter.line_segment([pt(5.4, 8.2), pt(7.0, 8.2)], fine);
            painter.line_segment([pt(5.4, 11.2), pt(7.0, 11.2)], fine);
            painter.line_segment([pt(5.4, 14.2), pt(7.0, 14.2)], fine);
        }

        // Desfazer (`TracoIcons.Undo`)
        Icon::Undo => {
            draw_poly(&[(8.2, 6.8), (4.2, 10.8), (8.2, 14.8)], false, line);
            let mut p = vec![pt(4.5, 10.8), pt(14.7, 10.8)];
            p.extend(arc_pts(14.7, 15.4, 4.6, -FRAC_PI_2, FRAC_PI_2, 10, &pt));
            p.push(pt(11.0, 20.0));
            painter.add(Shape::line(p, line));
        }

        // Refazer (`TracoIcons.Redo`)
        Icon::Redo => {
            draw_poly(&[(15.8, 6.8), (19.8, 10.8), (15.8, 14.8)], false, line);
            let mut p = vec![pt(19.5, 10.8), pt(9.3, 10.8)];
            p.extend(arc_pts(9.3, 15.4, 4.6, -FRAC_PI_2, -1.5 * PI, 10, &pt));
            p.push(pt(13.0, 20.0));
            painter.add(Shape::line(p, line));
        }

        // Nova página (`TracoIcons.AddPage`)
        Icon::AddPage => {
            draw_poly(&[(5.5, 3.8), (14.2, 3.8), (18.0, 7.6), (18.0, 20.4), (5.5, 20.4)], true, line);
            draw_poly(&[(14.0, 3.8), (14.0, 7.8), (18.0, 7.8)], false, fine);
            painter.line_segment([pt(11.2, 11.2), pt(11.2, 16.2)], line);
            painter.line_segment([pt(8.7, 13.7), pt(13.7, 13.7)], line);
        }

        // Exportar (`TracoIcons.Export`)
        Icon::Export => {
            painter.line_segment([pt(12.0, 14.8), pt(12.0, 4.2)], line);
            draw_poly(&[(8.2, 8.0), (12.0, 4.2), (15.8, 8.0)], false, line);
            draw_poly(&[(5.0, 13.5), (5.0, 19.5), (19.0, 19.5), (19.0, 13.5)], false, line);
        }

        // Mais opções (`TracoIcons.More` — círculo com 3 pontos)
        Icon::More => {
            painter.circle_stroke(pt(12.0, 12.0), 8.6 * sc, line);
            for x in [8.2, 12.0, 15.8] {
                painter.circle_filled(pt(x, 12.0), 1.15 * sc, color);
            }
        }

        // Página / Visualização (`TracoIcons.ScreenView` — folha + olho)
        Icon::ScreenView => {
            draw_poly(&[(5.5, 4.0), (15.0, 4.0), (18.5, 7.5), (18.5, 12.0)], false, line);
            draw_poly(&[(5.5, 4.0), (4.0, 5.5), (4.0, 18.5), (5.5, 20.0), (10.5, 20.0)], false, line);
            painter.line_segment([pt(7.5, 8.5), pt(13.5, 8.5)], fine);
            painter.line_segment([pt(7.5, 12.0), pt(11.5, 12.0)], fine);
            // Olho no canto inferior direito
            let mut eye = quad_pts(pt(12.5, 17.2), pt(17.3, 13.4), pt(22.0, 17.2), 8);
            eye.extend(quad_pts(pt(22.0, 17.2), pt(17.3, 21.0), pt(12.5, 17.2), 8));
            painter.add(Shape::line(eye, line));
            painter.circle_filled(pt(17.3, 17.2), 1.15 * sc, color);
        }

        Icon::Fullscreen => {
            draw_poly(&[(4.5, 9.0), (4.5, 4.5), (9.0, 4.5)], false, line);
            draw_poly(&[(15.0, 4.5), (19.5, 4.5), (19.5, 9.0)], false, line);
            draw_poly(&[(19.5, 15.0), (19.5, 19.5), (15.0, 19.5)], false, line);
            draw_poly(&[(9.0, 19.5), (4.5, 19.5), (4.5, 15.0)], false, line);
        }

        Icon::ExitFullscreen => {
            draw_poly(&[(9.0, 4.5), (9.0, 9.0), (4.5, 9.0)], false, line);
            draw_poly(&[(15.0, 4.5), (15.0, 9.0), (19.5, 9.0)], false, line);
            draw_poly(&[(15.0, 19.5), (15.0, 15.0), (19.5, 15.0)], false, line);
            draw_poly(&[(9.0, 19.5), (9.0, 15.0), (4.5, 15.0)], false, line);
        }

        // Ajustes (`TracoIcons.Settings` — 2 controles deslizantes)
        Icon::Settings => {
            painter.line_segment([pt(4.0, 7.5), pt(13.0, 7.5)], line);
            painter.line_segment([pt(17.0, 7.5), pt(20.0, 7.5)], line);
            painter.line_segment([pt(4.0, 16.5), pt(8.0, 16.5)], line);
            painter.line_segment([pt(12.0, 16.5), pt(20.0, 16.5)], line);
            painter.circle(pt(15.0, 7.5), 2.1 * sc, tint_fill, tint_st);
            painter.circle(pt(10.0, 16.5), 2.1 * sc, tint_fill, tint_st);
        }

        // Cronômetro (`TracoIcons.Timer`)
        Icon::Timer => {
            painter.circle_stroke(pt(12.0, 13.2), 7.2 * sc, line);
            painter.line_segment([pt(9.5, 3.5), pt(14.5, 3.5)], line);
            painter.line_segment([pt(12.0, 3.5), pt(12.0, 6.0)], line);
            painter.line_segment([pt(12.0, 13.2), pt(15.2, 10.0)], line);
            painter.line_segment([pt(18.0, 6.8), pt(19.5, 5.3)], fine);
        }

        Icon::Folder => {
            draw_poly(
                &[(3.5, 6.5), (9.5, 6.5), (11.5, 9.0), (20.5, 9.0), (20.5, 18.5), (3.5, 18.5)],
                true,
                line,
            );
        }

        Icon::Search => {
            painter.circle_stroke(pt(10.5, 10.5), 5.5 * sc, line);
            painter.line_segment([pt(14.8, 14.8), pt(19.5, 19.5)], line);
        }

        // Lixeira (`TracoIcons.Trash`)
        Icon::Trash => {
            painter.line_segment([pt(4.5, 6.8), pt(19.5, 6.8)], line);
            draw_poly(&[(9.2, 6.8), (9.2, 4.6), (14.8, 4.6), (14.8, 6.8)], false, line);
            draw_poly(&[(6.8, 6.8), (7.7, 20.5), (16.3, 20.5), (17.2, 6.8)], false, line);
            painter.line_segment([pt(10.2, 10.8), pt(10.2, 16.3)], fine);
            painter.line_segment([pt(13.8, 10.8), pt(13.8, 16.3)], fine);
        }

        Icon::Star => {
            let mut pts = Vec::with_capacity(11);
            for i in 0..=10 {
                let a = -FRAC_PI_2 + (i as f32) * PI / 5.0;
                let r = if i % 2 == 0 { 8.5 } else { 3.8 };
                pts.push(pt(12.0 + r * a.cos(), 12.2 + r * a.sin()));
            }
            painter.add(Shape::line(pts, line));
        }

        Icon::Pdf => {
            draw_poly(&[(5.5, 3.8), (14.2, 3.8), (18.0, 7.6), (18.0, 20.4), (5.5, 20.4)], true, line);
            draw_poly(&[(14.0, 3.8), (14.0, 7.8), (18.0, 7.8)], false, fine);
            painter.line_segment([pt(8.5, 12.5), pt(15.0, 12.5)], fine);
            painter.line_segment([pt(8.5, 16.0), pt(13.0, 16.0)], fine);
        }

        Icon::QuickNote => {
            draw_poly(&[(5.5, 4.0), (15.0, 4.0), (15.0, 7.0)], false, fine);
            draw_poly(&[(5.5, 4.0), (5.5, 20.0), (18.5, 20.0), (18.5, 13.0)], false, line);
            painter.line_segment([pt(11.0, 14.0), pt(19.5, 5.5)], bold);
        }

        Icon::ColorWheel => {
            let segs = [
                Color32::from_rgb(0xFF, 0x3B, 0x30),
                Color32::from_rgb(0xFF, 0x95, 0x00),
                Color32::from_rgb(0xFF, 0xCC, 0x00),
                Color32::from_rgb(0x34, 0xC7, 0x59),
                Color32::from_rgb(0x32, 0xAD, 0xE6),
                Color32::from_rgb(0x5B, 0x7C, 0xFF),
                Color32::from_rgb(0xAF, 0x52, 0xDE),
                Color32::from_rgb(0xFF, 0x2D, 0x55),
            ];
            for (i, &c) in segs.iter().enumerate() {
                let a0 = TAU * i as f32 / segs.len() as f32;
                let a1 = TAU * (i + 1) as f32 / segs.len() as f32;
                let am = (a0 + a1) * 0.5;
                let r = 8.0;
                painter.add(Shape::line(
                    vec![
                        pt(12.0 + r * a0.cos(), 12.0 + r * a0.sin()),
                        pt(12.0 + r * am.cos(), 12.0 + r * am.sin()),
                        pt(12.0 + r * a1.cos(), 12.0 + r * a1.sin()),
                    ],
                    Stroke::new((3.1 * sc).max(2.2), c),
                ));
            }
        }

        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![pt(7.5, 5.2), pt(18.5, 12.0), pt(7.5, 18.8)],
                color,
                Stroke::NONE,
            ));
        }

        Icon::Pause => {
            painter.rect_filled(Rect::from_min_size(pt(6.5, 5.0), Vec2::new(3.6 * sc, 14.0 * sc)), 1.2 * sc, color);
            painter.rect_filled(Rect::from_min_size(pt(13.9, 5.0), Vec2::new(3.6 * sc, 14.0 * sc)), 1.2 * sc, color);
        }

        Icon::Paste => {
            painter.rect_stroke(
                Rect::from_min_size(pt(5.0, 5.5), Vec2::new(14.0 * sc, 15.0 * sc)),
                2.0 * sc,
                line,
                egui::StrokeKind::Middle,
            );
            painter.rect(
                Rect::from_min_size(pt(8.5, 3.5), Vec2::new(7.0 * sc, 3.5 * sc)),
                1.2 * sc,
                tint_fill,
                tint_st,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([pt(8.5, 11.5), pt(15.5, 11.5)], fine);
            painter.line_segment([pt(8.5, 15.2), pt(13.5, 15.2)], fine);
        }

        Icon::DashSolid => {
            painter.line_segment([pt(3.5, 12.0), pt(20.5, 12.0)], bold);
        }

        Icon::DashDashed => {
            for (x0, x1) in [(3.2, 7.4), (9.9, 14.1), (16.6, 20.8)] {
                painter.line_segment([pt(x0, 12.0), pt(x1, 12.0)], bold);
            }
        }

        Icon::DashDotted => {
            for x in [4.5, 9.5, 14.5, 19.5] {
                painter.circle_filled(pt(x, 12.0), 1.3 * sc, color);
            }
        }

        Icon::Text => {
            // Letra "T" vetorial limpa com serifas sutis de tipografia
            painter.line_segment([pt(5.0, 5.5), pt(19.0, 5.5)], bold);
            painter.line_segment([pt(5.0, 5.5), pt(5.0, 8.0)], line);
            painter.line_segment([pt(19.0, 5.5), pt(19.0, 8.0)], line);
            painter.line_segment([pt(12.0, 5.5), pt(12.0, 19.0)], bold);
            painter.line_segment([pt(9.0, 19.0), pt(15.0, 19.0)], line);
        }
    }
}

pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    size: Vec2,
    fill: Color32,
    fg: Color32,
    rounding: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if resp.hovered() && fill == Color32::TRANSPARENT {
        Color32::from_white_alpha(20)
    } else if resp.hovered() {
        fill.gamma_multiply(1.12)
    } else {
        fill
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, rounding, bg);
    }
    let icon_rect = rect.shrink((size.x.min(size.y) * 0.16).max(3.5));
    paint_icon(ui.painter(), icon_rect, icon, fg);
    resp.on_hover_text(tooltip)
}

/// Botão de ícone desktop silencioso: transparente em repouso, hover sutil, destaque apenas quando ativo.
pub fn flat_icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    tooltip: &str,
    size: Vec2,
    active: bool,
    active_bg: Color32,
    hover_bg: Color32,
    fg_idle: Color32,
    fg_active: Color32,
    rounding: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (bg, fg) = if active {
        (active_bg, fg_active)
    } else if resp.hovered() {
        (hover_bg, fg_active)
    } else {
        (Color32::TRANSPARENT, fg_idle)
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, rounding, bg);
    }
    let icon_rect = rect.shrink((size.x.min(size.y) * 0.18).max(4.0));
    paint_icon(ui.painter(), icon_rect, icon, fg);
    resp.on_hover_text(tooltip)
}

pub fn inline_icon(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), rect, icon, color);
}

/// Desenha uma seta vetorial para baixo (substitui o glifo Unicode `▾` ausente na fonte Satoshi).
pub fn paint_chevron_down(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let hw = size * 0.42;
    let hh = size * 0.24;
    let pts = vec![
        Pos2::new(center.x - hw, center.y - hh),
        Pos2::new(center.x, center.y + hh),
        Pos2::new(center.x + hw, center.y - hh),
    ];
    painter.add(Shape::line(pts, Stroke::new(1.5_f32, color)));
}

/// Desenha a alça pontilhada (grip estilo Photoshop) para arrastar a barra de ferramentas.
pub fn paint_grip_dots(painter: &egui::Painter, rect: Rect, horizontal_bar: bool, color: Color32) {
    let c = rect.center();
    if horizontal_bar {
        for dx in [-2.2_f32, 2.2] {
            for dy in [-5.0_f32, 0.0, 5.0] {
                painter.circle_filled(Pos2::new(c.x + dx, c.y + dy), 1.2, color);
            }
        }
    } else {
        for dx in [-5.0_f32, 0.0, 5.0] {
            for dy in [-2.2_f32, 2.2] {
                painter.circle_filled(Pos2::new(c.x + dx, c.y + dy), 1.2, color);
            }
        }
    }
}
