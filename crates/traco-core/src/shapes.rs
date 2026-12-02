use std::f64::consts::PI;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::geometry::Geo;

/// Catálogo completo das 53 formas geométricas, fluxos, matemática, física, química e tabelas,
/// espelhando `app.traco.core.ink.ShapeKind`.
/// Nota: `Table` recebe id 65 (corrigindo a colisão com `Spring = 60` no original).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShapeKind {
    // Básicas e Polígonos (19)
    Line = 0,
    Rect = 1,
    RoundedRect = 2,
    Circle = 3,
    Ellipse = 4,
    Semicircle = 13,
    Triangle = 5,
    RightTriangle = 6,
    Diamond = 7,
    Parallelogram = 11,
    Trapezoid = 12,
    Pentagon = 8,
    Hexagon = 9,
    Octagon = 14,
    Star = 10,
    Star6 = 15,
    Cross = 16,
    Heart = 17,
    Speech = 18,

    // Setas e Fluxogramas (9)
    Arrow = 20,
    DoubleArrow = 21,
    ElbowArrow = 24,
    CurvedArrow = 25,
    Equilibrium = 22,
    BlockArrow = 23,
    BraceLeft = 26,
    FlowDecision = 27,
    FlowDoc = 28,

    // Matemática e Geometria 3D (11)
    Axes = 40,
    Axes4Q = 44,
    Axes3D = 45,
    SineWave = 46,
    Parabola = 47,
    RightAngle = 48,
    Cube = 41,
    Pyramid = 49,
    Cylinder = 42,
    Cone = 43,
    Sphere = 50,

    // Física e Circuitos (5)
    Spring = 60,
    Resistor = 61,
    Capacitor = 62,
    Inductor = 63,
    LensConvex = 64,

    // Química e Laboratório (8)
    Benzene = 30,
    Cyclohexane = 34,
    Cyclopentane = 35,
    Beaker = 31,
    Flask = 32,
    Volumetric = 36,
    TestTube = 33,
    Funnel = 37,

    // Tabelas (1)
    Table = 65,
}

impl ShapeKind {
    pub const ALL: &'static [ShapeKind] = &[
        Self::Line,
        Self::Rect,
        Self::RoundedRect,
        Self::Circle,
        Self::Ellipse,
        Self::Semicircle,
        Self::Triangle,
        Self::RightTriangle,
        Self::Diamond,
        Self::Parallelogram,
        Self::Trapezoid,
        Self::Pentagon,
        Self::Hexagon,
        Self::Octagon,
        Self::Star,
        Self::Star6,
        Self::Cross,
        Self::Heart,
        Self::Speech,
        Self::Arrow,
        Self::DoubleArrow,
        Self::ElbowArrow,
        Self::CurvedArrow,
        Self::Equilibrium,
        Self::BlockArrow,
        Self::BraceLeft,
        Self::FlowDecision,
        Self::FlowDoc,
        Self::Axes,
        Self::Axes4Q,
        Self::Axes3D,
        Self::SineWave,
        Self::Parabola,
        Self::RightAngle,
        Self::Cube,
        Self::Pyramid,
        Self::Cylinder,
        Self::Cone,
        Self::Sphere,
        Self::Spring,
        Self::Resistor,
        Self::Capacitor,
        Self::Inductor,
        Self::LensConvex,
        Self::Benzene,
        Self::Cyclohexane,
        Self::Cyclopentane,
        Self::Beaker,
        Self::Flask,
        Self::Volumetric,
        Self::TestTube,
        Self::Funnel,
        Self::Table,
    ];

    pub const QUICK_BAR: &'static [ShapeKind] = &[
        Self::Line,
        Self::Arrow,
        Self::Rect,
        Self::Circle,
        Self::Triangle,
        Self::Diamond,
        Self::Axes,
        Self::Cube,
    ];

    pub const GROUPS: &'static [&'static str] = &[
        "Básicas",
        "Setas e Fluxo",
        "Matemática",
        "Física",
        "Química",
        "Tabelas",
    ];

    pub const fn id(self) -> i32 {
        self as i32
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Line => "Linha",
            Self::Rect => "Retângulo",
            Self::RoundedRect => "Arredondado",
            Self::Circle => "Círculo",
            Self::Ellipse => "Elipse",
            Self::Semicircle => "Semicírculo",
            Self::Triangle => "Triângulo",
            Self::RightTriangle => "Tri. retângulo",
            Self::Diamond => "Losango",
            Self::Parallelogram => "Paralelogramo",
            Self::Trapezoid => "Trapézio",
            Self::Pentagon => "Pentágono",
            Self::Hexagon => "Hexágono",
            Self::Octagon => "Octógono",
            Self::Star => "Estrela 5",
            Self::Star6 => "Estrela 6",
            Self::Cross => "Cruz",
            Self::Heart => "Coração",
            Self::Speech => "Balão",
            Self::Arrow => "Seta",
            Self::DoubleArrow => "Seta dupla",
            Self::ElbowArrow => "Seta em L",
            Self::CurvedArrow => "Seta curva",
            Self::Equilibrium => "Equilíbrio",
            Self::BlockArrow => "Seta bloco",
            Self::BraceLeft => "Chave",
            Self::FlowDecision => "Decisão",
            Self::FlowDoc => "Documento",
            Self::Axes => "Eixos X-Y",
            Self::Axes4Q => "4 Quadrantes",
            Self::Axes3D => "Eixos 3D",
            Self::SineWave => "Senoide",
            Self::Parabola => "Parábola",
            Self::RightAngle => "Ângulo reto",
            Self::Cube => "Cubo 3D",
            Self::Pyramid => "Pirâmide 3D",
            Self::Cylinder => "Cilindro 3D",
            Self::Cone => "Cone 3D",
            Self::Sphere => "Esfera 3D",
            Self::Spring => "Mola",
            Self::Resistor => "Resistor",
            Self::Capacitor => "Capacitor",
            Self::Inductor => "Indutor",
            Self::LensConvex => "Lente conv.",
            Self::Benzene => "Benzeno",
            Self::Cyclohexane => "Ciclohexano",
            Self::Cyclopentane => "Ciclopentano",
            Self::Beaker => "Béquer",
            Self::Flask => "Erlenmeyer",
            Self::Volumetric => "Balão vol.",
            Self::TestTube => "Tubo ensaio",
            Self::Funnel => "Funil",
            Self::Table => "Tabela",
        }
    }

    pub const fn group(self) -> &'static str {
        match self {
            Self::Line
            | Self::Rect
            | Self::RoundedRect
            | Self::Circle
            | Self::Ellipse
            | Self::Semicircle
            | Self::Triangle
            | Self::RightTriangle
            | Self::Diamond
            | Self::Parallelogram
            | Self::Trapezoid
            | Self::Pentagon
            | Self::Hexagon
            | Self::Octagon
            | Self::Star
            | Self::Star6
            | Self::Cross
            | Self::Heart
            | Self::Speech => "Básicas",
            Self::Arrow
            | Self::DoubleArrow
            | Self::ElbowArrow
            | Self::CurvedArrow
            | Self::Equilibrium
            | Self::BlockArrow
            | Self::BraceLeft
            | Self::FlowDecision
            | Self::FlowDoc => "Setas e Fluxo",
            Self::Axes
            | Self::Axes4Q
            | Self::Axes3D
            | Self::SineWave
            | Self::Parabola
            | Self::RightAngle
            | Self::Cube
            | Self::Pyramid
            | Self::Cylinder
            | Self::Cone
            | Self::Sphere => "Matemática",
            Self::Spring | Self::Resistor | Self::Capacitor | Self::Inductor | Self::LensConvex => {
                "Física"
            }
            Self::Benzene
            | Self::Cyclohexane
            | Self::Cyclopentane
            | Self::Beaker
            | Self::Flask
            | Self::Volumetric
            | Self::TestTube
            | Self::Funnel => "Química",
            Self::Table => "Tabelas",
        }
    }
}

struct PolyBuilder {
    list: Vec<Vec<f32>>,
    cur: Vec<f32>,
    step: f32,
}

impl PolyBuilder {
    fn new() -> Self {
        Self {
            list: Vec::new(),
            cur: Vec::new(),
            step: 5.0,
        }
    }

    fn move_to(&mut self, x: f32, y: f32) {
        self.flush();
        self.cur.push(x);
        self.cur.push(y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        if self.cur.len() < 2 {
            self.cur.push(x);
            self.cur.push(y);
            return;
        }
        let px = self.cur[self.cur.len() - 2];
        let py = self.cur[self.cur.len() - 1];
        let n = (((x - px).hypot(y - py) / self.step) as usize).max(1);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            self.cur.push(px + (x - px) * t);
            self.cur.push(py + (y - py) * t);
        }
    }

    fn poly(&mut self, pts: &[(f32, f32)], closed: bool) {
        if pts.is_empty() {
            return;
        }
        self.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            self.line_to(x, y);
        }
        if closed && pts.len() >= 2 {
            self.line_to(pts[0].0, pts[0].1);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ellipse(
        &mut self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        from: f64,
        to: f64,
        new_path: bool,
    ) {
        let n = (((to - from).abs() * rx.max(ry) as f64) / 4.0)
            .floor()
            .max(28.0) as usize;
        for i in 0..=n {
            let a = from + (to - from) * (i as f64) / (n as f64);
            let x = cx + rx * (a.cos() as f32);
            let y = cy + ry * (a.sin() as f32);
            if i == 0 && new_path {
                self.move_to(x, y);
            } else {
                self.cur.push(x);
                self.cur.push(y);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn quad(
        &mut self,
        x0: f32,
        y0: f32,
        cx: f32,
        cy: f32,
        x1: f32,
        y1: f32,
        new_path: bool,
    ) {
        let approx = (cx - x0).hypot(cy - y0) + (x1 - cx).hypot(y1 - cy);
        let n = ((approx / 4.0) as usize).max(16);
        if new_path {
            self.move_to(x0, y0);
        }
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let x = u * u * x0 + 2.0 * u * t * cx + t * t * x1;
            let y = u * u * y0 + 2.0 * u * t * cy + t * t * y1;
            self.cur.push(x);
            self.cur.push(y);
        }
    }

    fn flush(&mut self) {
        if self.cur.len() >= 4 {
            self.list.push(std::mem::take(&mut self.cur));
        } else {
            self.cur.clear();
        }
    }

    fn build(mut self) -> Vec<Vec<f32>> {
        self.flush();
        self.list
    }
}

static TABLE_ROWS: AtomicUsize = AtomicUsize::new(3);
static TABLE_COLS: AtomicUsize = AtomicUsize::new(3);

/// Fábrica de polilinhas para todas as 53 formas, espelhando `ShapeFactory`.
pub struct ShapeFactory;

impl ShapeFactory {
    pub fn set_table_size(rows: usize, cols: usize) {
        TABLE_ROWS.store(rows.clamp(1, 20), Ordering::Relaxed);
        TABLE_COLS.store(cols.clamp(1, 12), Ordering::Relaxed);
    }

    pub fn table_size() -> (usize, usize) {
        (
            TABLE_ROWS.load(Ordering::Relaxed),
            TABLE_COLS.load(Ordering::Relaxed),
        )
    }

    pub fn build(kind: ShapeKind, ax: f32, ay: f32, bx: f32, by: f32) -> Vec<Vec<f32>> {
        let l = ax.min(bx);
        let r = ax.max(bx);
        let t = ay.min(by);
        let b = ay.max(by);
        let w = (r - l).max(1.0);
        let h = (b - t).max(1.0);
        let cx = (l + r) * 0.5;
        let cy = (t + b) * 0.5;
        let pt = |fx: f32, fy: f32| (l + w * fx, t + h * fy);
        let mut p = PolyBuilder::new();

        match kind {
            ShapeKind::Line => {
                p.move_to(ax, ay);
                p.line_to(bx, by);
            }
            ShapeKind::Arrow => Self::arrow(&mut p, ax, ay, bx, by, true, false),
            ShapeKind::DoubleArrow => Self::arrow(&mut p, ax, ay, bx, by, true, true),
            ShapeKind::ElbowArrow => {
                p.move_to(ax, ay);
                p.line_to(ax, by);
                p.line_to(bx, by);
                let hl = (w * 0.2).max(12.0).min(36.0);
                let dir = if bx >= ax { 1.0 } else { -1.0 };
                p.move_to(bx - dir * hl, by - hl * 0.65);
                p.line_to(bx, by);
                p.line_to(bx - dir * hl, by + hl * 0.65);
            }
            ShapeKind::CurvedArrow => {
                let ctrl_x = (ax + bx) * 0.5 - (by - ay) * 0.35;
                let ctrl_y = (ay + by) * 0.5 + (bx - ax) * 0.35;
                p.quad(ax, ay, ctrl_x, ctrl_y, bx, by, true);
                let ang = ((by - ctrl_y) as f64).atan2((bx - ctrl_x) as f64);
                let hl = (w.hypot(h) * 0.16).max(12.0).min(36.0) as f64;
                p.move_to(
                    bx - (hl * (ang - 0.48).cos()) as f32,
                    by - (hl * (ang - 0.48).sin()) as f32,
                );
                p.line_to(bx, by);
                p.line_to(
                    bx - (hl * (ang + 0.48).cos()) as f32,
                    by - (hl * (ang + 0.48).sin()) as f32,
                );
            }
            ShapeKind::Equilibrium => {
                let g = (h * 0.18).max(8.0);
                p.move_to(l, cy - g);
                p.line_to(r, cy - g);
                p.line_to(r - g * 1.6, cy - g * 2.4);
                p.move_to(r, cy + g);
                p.line_to(l, cy + g);
                p.line_to(l + g * 1.6, cy + g * 2.4);
            }
            ShapeKind::BlockArrow => p.poly(
                &[
                    pt(0.0, 0.3),
                    pt(0.6, 0.3),
                    pt(0.6, 0.0),
                    pt(1.0, 0.5),
                    pt(0.6, 1.0),
                    pt(0.6, 0.7),
                    pt(0.0, 0.7),
                ],
                true,
            ),
            ShapeKind::BraceLeft => {
                let mw = (w * 0.45).min(36.0);
                p.quad(l + mw, t, l + mw * 0.5, t, l + mw * 0.5, t + h * 0.22, true);
                p.line_to(l + mw * 0.5, cy - h * 0.08);
                p.quad(l + mw * 0.5, cy, l, cy, l, cy, false);
                p.quad(l, cy, l + mw * 0.5, cy, l + mw * 0.5, cy + h * 0.08, false);
                p.line_to(l + mw * 0.5, b - h * 0.22);
                p.quad(l + mw * 0.5, b, l + mw, b, l + mw, b, false);
            }
            ShapeKind::FlowDecision => {
                p.poly(&[pt(0.5, 0.0), pt(1.0, 0.5), pt(0.5, 1.0), pt(0.0, 0.5)], true);
            }
            ShapeKind::FlowDoc => {
                let wb = b - h * 0.12;
                p.move_to(l, wb);
                p.line_to(l, t);
                p.line_to(r, t);
                p.line_to(r, wb);
                p.quad(r, wb, l + w * 0.75, b + h * 0.06, cx, wb, false);
                p.quad(cx, wb, l + w * 0.25, wb - h * 0.14, l, wb, false);
            }
            ShapeKind::Rect => p.poly(&[(l, t), (r, t), (r, b), (l, b)], true),
            ShapeKind::RoundedRect => {
                let rr = w.min(h) * 0.18;
                p.move_to(l + rr, t);
                p.line_to(r - rr, t);
                p.ellipse(r - rr, t + rr, rr, rr, -PI / 2.0, 0.0, false);
                p.line_to(r, b - rr);
                p.ellipse(r - rr, b - rr, rr, rr, 0.0, PI / 2.0, false);
                p.line_to(l + rr, b);
                p.ellipse(l + rr, b - rr, rr, rr, PI / 2.0, PI, false);
                p.line_to(l, t + rr);
                p.ellipse(l + rr, t + rr, rr, rr, PI, 1.5 * PI, false);
            }
            ShapeKind::Circle => {
                let rad = w.min(h) * 0.5;
                p.ellipse(cx, cy, rad, rad, 0.0, 2.0 * PI, true);
            }
            ShapeKind::Ellipse => p.ellipse(cx, cy, w * 0.5, h * 0.5, 0.0, 2.0 * PI, true),
            ShapeKind::Semicircle => {
                p.ellipse(cx, b, w * 0.5, h, PI, 2.0 * PI, true);
                p.line_to(l, b);
            }
            ShapeKind::Triangle => p.poly(&[pt(0.5, 0.0), pt(1.0, 1.0), pt(0.0, 1.0)], true),
            ShapeKind::RightTriangle => p.poly(&[pt(0.0, 0.0), pt(1.0, 1.0), pt(0.0, 1.0)], true),
            ShapeKind::Diamond => {
                p.poly(&[pt(0.5, 0.0), pt(1.0, 0.5), pt(0.5, 1.0), pt(0.0, 0.5)], true);
            }
            ShapeKind::Pentagon => p.poly(&Self::regular(5, cx, cy, w * 0.5, h * 0.5, -PI / 2.0), true),
            ShapeKind::Hexagon => {
                p.poly(&Self::regular(6, cx, cy, w * 0.5, h * 0.5, -PI / 2.0 + PI / 6.0), true);
            }
            ShapeKind::Octagon => {
                p.poly(&Self::regular(8, cx, cy, w * 0.5, h * 0.5, -PI / 2.0 + PI / 8.0), true);
            }
            ShapeKind::Star => p.poly(&Self::star_points(5, cx, cy, w * 0.5, h * 0.5, 0.42), true),
            ShapeKind::Star6 => p.poly(&Self::star_points(6, cx, cy, w * 0.5, h * 0.5, 0.52), true),
            ShapeKind::Cross => p.poly(
                &[
                    pt(0.35, 0.0),
                    pt(0.65, 0.0),
                    pt(0.65, 0.35),
                    pt(1.0, 0.35),
                    pt(1.0, 0.65),
                    pt(0.65, 0.65),
                    pt(0.65, 1.0),
                    pt(0.35, 1.0),
                    pt(0.35, 0.65),
                    pt(0.0, 0.65),
                    pt(0.0, 0.35),
                    pt(0.35, 0.35),
                ],
                true,
            ),
            ShapeKind::Heart => {
                let n = 64;
                for i in 0..=n {
                    let a = 2.0 * PI * i as f64 / n as f64;
                    let hx = 16.0 * a.sin().powi(3);
                    let hy = -(13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos());
                    let x = cx + (hx / 17.0) as f32 * (w * 0.5);
                    let y = cy + ((hy - 1.5) / 16.5) as f32 * (h * 0.5);
                    if i == 0 {
                        p.move_to(x, y);
                    } else {
                        p.line_to(x, y);
                    }
                }
            }
            ShapeKind::Speech => {
                let body_b = t + h * 0.78;
                p.poly(
                    &[
                        (l, t),
                        (r, t),
                        (r, body_b),
                        (l + w * 0.46, body_b),
                        (l + w * 0.22, b),
                        (l + w * 0.28, body_b),
                        (l, body_b),
                    ],
                    true,
                );
            }
            ShapeKind::Parallelogram => {
                p.poly(&[pt(0.22, 0.0), pt(1.0, 0.0), pt(0.78, 1.0), pt(0.0, 1.0)], true);
            }
            ShapeKind::Trapezoid => {
                p.poly(&[pt(0.22, 0.0), pt(0.78, 0.0), pt(1.0, 1.0), pt(0.0, 1.0)], true);
            }

            // Química
            ShapeKind::Benzene => {
                p.poly(&Self::regular(6, cx, cy, w * 0.5, h * 0.5, -PI / 2.0), true);
                p.ellipse(cx, cy, w * 0.27, h * 0.27, 0.0, 2.0 * PI, true);
            }
            ShapeKind::Cyclohexane => {
                p.poly(&Self::regular(6, cx, cy, w * 0.5, h * 0.5, -PI / 2.0), true);
            }
            ShapeKind::Cyclopentane => {
                p.poly(&Self::regular(5, cx, cy, w * 0.5, h * 0.5, -PI / 2.0), true);
            }
            ShapeKind::Beaker => {
                p.move_to(l, t);
                p.line_to(r, t);
                p.move_to(l + w * 0.08, t);
                p.line_to(l + w * 0.08, b);
                p.line_to(r - w * 0.08, b);
                p.line_to(r - w * 0.08, t);
                p.move_to(l + w * 0.08, t + h * 0.55);
                p.line_to(r - w * 0.08, t + h * 0.55);
            }
            ShapeKind::Flask => p.poly(
                &[
                    pt(0.38, 0.0),
                    pt(0.62, 0.0),
                    pt(0.62, 0.35),
                    pt(1.0, 1.0),
                    pt(0.0, 1.0),
                    pt(0.38, 0.35),
                ],
                true,
            ),
            ShapeKind::Volumetric => {
                let neck_l = l + w * 0.41;
                let neck_r = l + w * 0.59;
                let bulb_cy = t + h * 0.72;
                let bulb_rx = w * 0.42;
                let bulb_ry = h * 0.28;
                p.move_to(neck_l - w * 0.04, t);
                p.line_to(neck_r + w * 0.04, t);
                p.move_to(neck_l, t);
                p.line_to(neck_l, t + h * 0.45);
                p.move_to(neck_r, t);
                p.line_to(neck_r, t + h * 0.45);
                p.move_to(neck_l - w * 0.03, t + h * 0.24);
                p.line_to(neck_r + w * 0.03, t + h * 0.24);
                p.ellipse(cx, bulb_cy, bulb_rx, bulb_ry, -0.35 * PI, 1.35 * PI, true);
            }
            ShapeKind::TestTube => {
                let rad = w * 0.3;
                p.move_to(cx - rad, t);
                p.line_to(cx - rad, b - rad);
                p.ellipse(cx, b - rad, rad, rad, PI, 0.0, false);
                p.line_to(cx + rad, t);
            }
            ShapeKind::Funnel => p.poly(
                &[
                    pt(0.0, 0.0),
                    pt(1.0, 0.0),
                    pt(0.58, 0.55),
                    pt(0.58, 1.0),
                    pt(0.42, 0.92),
                    pt(0.42, 0.55),
                ],
                true,
            ),

            ShapeKind::Table => {
                let (rows, cols) = Self::table_size();
                let rows = rows.clamp(1, 20);
                let cols = cols.clamp(1, 12);
                p.poly(&[(l, t), (r, t), (r, b), (l, b)], true);
                for i in 1..rows {
                    let y = t + h * i as f32 / rows as f32;
                    p.move_to(l, y);
                    p.line_to(r, y);
                }
                for j in 1..cols {
                    let x = l + w * j as f32 / cols as f32;
                    p.move_to(x, t);
                    p.line_to(x, b);
                }
            }

            // Matemática & 3D
            ShapeKind::Axes => {
                let g = w.min(h) * 0.05 + 6.0;
                p.move_to(l, b);
                p.line_to(r, b);
                p.line_to(r - g, b - g * 0.6);
                p.move_to(r, b);
                p.line_to(r - g, b + g * 0.6);
                p.move_to(l, b);
                p.line_to(l, t);
                p.line_to(l - g * 0.6, t + g);
                p.move_to(l, t);
                p.line_to(l + g * 0.6, t + g);
            }
            ShapeKind::Axes4Q => {
                let g = w.min(h) * 0.045 + 6.0;
                p.move_to(l, cy);
                p.line_to(r, cy);
                p.line_to(r - g, cy - g * 0.6);
                p.move_to(r, cy);
                p.line_to(r - g, cy + g * 0.6);
                p.move_to(cx, b);
                p.line_to(cx, t);
                p.line_to(cx - g * 0.6, t + g);
                p.move_to(cx, t);
                p.line_to(cx + g * 0.6, t + g);
            }
            ShapeKind::Axes3D => {
                let ox = l + w * 0.36;
                let oy = t + h * 0.62;
                Self::arrow(&mut p, ox, oy, ox, t, true, false);
                Self::arrow(&mut p, ox, oy, r, oy, true, false);
                Self::arrow(&mut p, ox, oy, l, b, true, false);
            }
            ShapeKind::SineWave => {
                let n = 64;
                for i in 0..=n {
                    let u = i as f32 / n as f32;
                    let x = l + w * u;
                    let y = cy - (h * 0.45) * ((u as f64) * 2.0 * PI).sin() as f32;
                    if i == 0 {
                        p.move_to(x, y);
                    } else {
                        p.line_to(x, y);
                    }
                }
            }
            ShapeKind::Parabola => {
                let n = 48;
                for i in 0..=n {
                    let u = -1.0 + 2.0 * i as f32 / n as f32;
                    let x = cx + u * (w * 0.5);
                    let py = b - (u * u) * h;
                    if i == 0 {
                        p.move_to(x, py);
                    } else {
                        p.line_to(x, py);
                    }
                }
            }
            ShapeKind::RightAngle => {
                let sq = w.min(h) * 0.22;
                p.move_to(l, t);
                p.line_to(l, b);
                p.line_to(r, b);
                p.move_to(l, b - sq);
                p.line_to(l + sq, b - sq);
                p.line_to(l + sq, b);
                p.move_to(l + sq * 0.48, b - sq * 0.48);
                p.line_to(l + sq * 0.52, b - sq * 0.48);
            }
            ShapeKind::Cube => {
                let d = w.min(h) * 0.3;
                p.poly(&[(l, t + d), (r - d, t + d), (r - d, b), (l, b)], true);
                p.poly(&[(l, t + d), (l + d, t), (r, t), (r - d, t + d)], false);
                p.move_to(r, t);
                p.line_to(r, b - d);
                p.line_to(r - d, b);
            }
            ShapeKind::Pyramid => {
                let apex = (cx, t);
                let bl = (l, b - h * 0.14);
                let br = (l + w * 0.74, b);
                let back_r = (r, b - h * 0.24);
                p.poly(&[apex, br, bl], true);
                p.poly(&[apex, back_r, br], false);
            }
            ShapeKind::Cylinder => {
                let ry = (h * 0.12).min(w * 0.25);
                p.ellipse(cx, t + ry, w * 0.5, ry, 0.0, 2.0 * PI, true);
                p.move_to(l, t + ry);
                p.line_to(l, b - ry);
                p.ellipse(cx, b - ry, w * 0.5, ry, PI, 0.0, false);
                p.line_to(r, t + ry);
            }
            ShapeKind::Cone => {
                let ry = (h * 0.12).min(w * 0.25);
                p.move_to(l, b - ry);
                p.line_to(cx, t);
                p.line_to(r, b - ry);
                p.ellipse(cx, b - ry, w * 0.5, ry, 0.0, 2.0 * PI, true);
            }
            ShapeKind::Sphere => {
                let rad = w.min(h) * 0.5;
                p.ellipse(cx, cy, rad, rad, 0.0, 2.0 * PI, true);
                p.ellipse(cx, cy, rad, rad * 0.32, 0.0, 2.0 * PI, true);
            }

            // Física & Circuitos
            ShapeKind::Spring => {
                p.move_to(l, cy);
                p.line_to(l + w * 0.1, cy);
                let coils = 6;
                let span_w = w * 0.8;
                let n = coils * 16;
                for i in 0..=n {
                    let u = i as f32 / n as f32;
                    let ang = u as f64 * coils as f64 * 2.0 * PI;
                    let x = l + w * 0.1 + span_w * u + (span_w / coils as f32 * 0.22) * ang.cos() as f32;
                    let y = cy - (h * 0.42) * ang.sin() as f32;
                    p.line_to(x, y);
                }
                p.line_to(r, cy);
            }
            ShapeKind::Resistor => {
                p.move_to(l, cy);
                p.line_to(l + w * 0.15, cy);
                let peaks = 6;
                let seg = (w * 0.7) / peaks as f32;
                for i in 0..peaks {
                    let x_mid = l + w * 0.15 + (i as f32 + 0.5) * seg;
                    let y_peak = if i % 2 == 0 {
                        t + h * 0.12
                    } else {
                        b - h * 0.12
                    };
                    p.line_to(x_mid, y_peak);
                }
                p.line_to(r - w * 0.15, cy);
                p.line_to(r, cy);
            }
            ShapeKind::Capacitor => {
                let gap = (w * 0.12).max(10.0);
                p.move_to(l, cy);
                p.line_to(cx - gap * 0.5, cy);
                p.move_to(cx - gap * 0.5, t + h * 0.1);
                p.line_to(cx - gap * 0.5, b - h * 0.1);
                p.move_to(cx + gap * 0.5, t + h * 0.1);
                p.line_to(cx + gap * 0.5, b - h * 0.1);
                p.move_to(cx + gap * 0.5, cy);
                p.line_to(r, cy);
            }
            ShapeKind::Inductor => {
                p.move_to(l, cy);
                p.line_to(l + w * 0.12, cy);
                let loops = 4;
                let lw = (w * 0.76) / loops as f32;
                for i in 0..loops {
                    let lcx = l + w * 0.12 + (i as f32 + 0.5) * lw;
                    p.ellipse(lcx, cy, lw * 0.5, h * 0.38, PI, 2.0 * PI, false);
                }
                p.line_to(r, cy);
            }
            ShapeKind::LensConvex => {
                p.quad(cx, t, r + w * 0.18, cy, cx, b, true);
                p.quad(cx, b, l - w * 0.18, cy, cx, t, false);
            }
        }
        p.build()
    }

    fn arrow(p: &mut PolyBuilder, ax: f32, ay: f32, bx: f32, by: f32, head: bool, tail: bool) {
        let len = (bx - ax).hypot(by - ay);
        let hl = (len * 0.18).max(14.0).min(42.0) as f64;
        let ang = ((by - ay) as f64).atan2((bx - ax) as f64);
        p.move_to(ax, ay);
        p.line_to(bx, by);
        let mut head_at = |x: f32, y: f32, a: f64| {
            p.move_to(
                x - (hl * (a - 0.45).cos()) as f32,
                y - (hl * (a - 0.45).sin()) as f32,
            );
            p.line_to(x, y);
            p.line_to(
                x - (hl * (a + 0.45).cos()) as f32,
                y - (hl * (a + 0.45).sin()) as f32,
            );
        };
        if head {
            head_at(bx, by, ang);
        }
        if tail {
            head_at(ax, ay, ang + PI);
        }
    }

    fn regular(n: usize, cx: f32, cy: f32, rx: f32, ry: f32, start: f64) -> Vec<(f32, f32)> {
        (0..n)
            .map(|i| {
                let a = start + i as f64 * 2.0 * PI / n as f64;
                (cx + rx * a.cos() as f32, cy + ry * a.sin() as f32)
            })
            .collect()
    }

    fn star_points(
        points: usize,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        inner_ratio: f32,
    ) -> Vec<(f32, f32)> {
        (0..points * 2)
            .map(|i| {
                let a = -PI / 2.0 + i as f64 * PI / points as f64;
                let k = if i % 2 == 0 { 1.0 } else { inner_ratio };
                (cx + rx * k * a.cos() as f32, cy + ry * k * a.sin() as f32)
            })
            .collect()
    }
}

/// Reconhecedor de formas à mão livre (Desenhar e Segurar), espelhando `ShapeRecognizer`.
pub struct ShapeRecognizer;

impl ShapeRecognizer {
    pub fn recognize(xs: &[f32], ys: &[f32], n: usize) -> Option<Vec<Vec<f32>>> {
        if n < 6 || xs.len() < n || ys.len() < n {
            return None;
        }
        let mut l = f32::INFINITY;
        let mut t = f32::INFINITY;
        let mut r = f32::NEG_INFINITY;
        let mut b = f32::NEG_INFINITY;
        let mut len = 0.0_f32;
        for i in 0..n {
            l = l.min(xs[i]);
            r = r.max(xs[i]);
            t = t.min(ys[i]);
            b = b.max(ys[i]);
            if i > 0 {
                len += (xs[i] - xs[i - 1]).hypot(ys[i] - ys[i - 1]);
            }
        }
        let w = r - l;
        let h = b - t;
        let diag = w.hypot(h);
        if diag < 25.0 || len < 25.0 {
            return None;
        }
        let end_dist = (xs[n - 1] - xs[0]).hypot(ys[n - 1] - ys[0]);

        // 1) Linha reta
        if end_dist / len > 0.88 {
            let mut x1 = xs[n - 1];
            let mut y1 = ys[n - 1];
            let deg = ((y1 - ys[0]) as f64)
                .atan2((x1 - xs[0]) as f64)
                .to_degrees()
                .abs();
            if !(4.5..=175.5).contains(&deg) {
                y1 = ys[0];
            } else if (deg - 90.0).abs() < 4.5 {
                x1 = xs[0];
            }
            return Some(ShapeFactory::build(ShapeKind::Line, xs[0], ys[0], x1, y1));
        }

        let raw_pts: Vec<(f32, f32)> = (0..n).map(|i| (xs[i], ys[i])).collect();

        // 2) Formas fechadas
        let is_closed = end_dist <= 0.34 * w.max(h) && len >= 1.8 * diag;
        if is_closed {
            let mut closed_pts = Vec::with_capacity(n + 1);
            closed_pts.extend_from_slice(&raw_pts);
            closed_pts.push((xs[0], ys[0]));
            let simp = Self::rdp(&closed_pts, 0.068 * diag);
            let corners = simp.len().saturating_sub(1);

            let cx = (l + r) * 0.5;
            let cy = (t + b) * 0.5;
            let rx = (w * 0.5).max(1.0);
            let ry = (h * 0.5).max(1.0);
            let mut dev = 0.0_f32;
            for i in 0..n {
                let dx = (xs[i] - cx) / rx;
                let dy = (ys[i] - cy) / ry;
                dev += ((dx * dx + dy * dy).sqrt() - 1.0).abs();
            }
            dev /= n as f32;

            if corners == 3 && dev > 0.08 {
                let snapped = Self::snap_polygon_vertices(&simp[..corners]);
                return Some(Self::polygon(&snapped));
            }
            if corners == 4 && dev > 0.085 {
                let v = &simp[..corners];
                if Self::is_axis_aligned(v) {
                    if (w - h).abs() / w.max(h) < 0.12 {
                        let half = (w + h) * 0.25;
                        return Some(ShapeFactory::build(
                            ShapeKind::Rect,
                            cx - half,
                            cy - half,
                            cx + half,
                            cy + half,
                        ));
                    }
                    return Some(ShapeFactory::build(ShapeKind::Rect, l, t, r, b));
                }
                return Some(Self::polygon(v));
            }
            if dev < 0.175 || corners > 6 {
                return if (w - h).abs() / w.max(h) < 0.18 {
                    let rad = (w + h) * 0.25;
                    Some(ShapeFactory::build(
                        ShapeKind::Circle,
                        cx - rad,
                        cy - rad,
                        cx + rad,
                        cy + rad,
                    ))
                } else {
                    Some(ShapeFactory::build(ShapeKind::Ellipse, l, t, r, b))
                };
            }
            if (5..=6).contains(&corners) {
                return Some(Self::polygon(&simp[..corners]));
            }
            return None;
        }

        // 3) Formas abertas (L / V / polilinhas limpas)
        let open_simp = Self::rdp(&raw_pts, 0.055 * diag);
        if (3..=4).contains(&open_simp.len()) && end_dist > 0.42 * diag {
            let mut straight_len = 0.0_f32;
            for i in 0..(open_simp.len() - 1) {
                straight_len += (open_simp[i + 1].0 - open_simp[i].0)
                    .hypot(open_simp[i + 1].1 - open_simp[i].1);
            }
            if straight_len / len > 0.91 {
                let snapped = Self::snap_polygon_vertices(&open_simp);
                let mut p = PolyBuilder::new();
                p.poly(&snapped, false);
                return Some(p.build());
            }
        }
        None
    }

    fn snap_polygon_vertices(v: &[(f32, f32)]) -> Vec<(f32, f32)> {
        if v.len() < 2 {
            return v.to_vec();
        }
        let mut out = v.to_vec();
        for i in 0..(out.len() - 1) {
            let (x0, y0) = out[i];
            let (x1, y1) = out[i + 1];
            let deg = ((y1 - y0) as f64)
                .atan2((x1 - x0) as f64)
                .to_degrees()
                .abs();
            if !(5.0..=175.0).contains(&deg) {
                out[i + 1] = (x1, y0);
            } else if (deg - 90.0).abs() < 5.0 {
                out[i + 1] = (x0, y1);
            }
        }
        out
    }

    fn polygon(v: &[(f32, f32)]) -> Vec<Vec<f32>> {
        let mut p = PolyBuilder::new();
        p.poly(v, true);
        p.build()
    }

    fn is_axis_aligned(v: &[(f32, f32)]) -> bool {
        for i in 0..v.len() {
            let (x0, y0) = v[i];
            let (x1, y1) = v[(i + 1) % v.len()];
            let raw = ((y1 - y0) as f64)
                .atan2((x1 - x0) as f64)
                .to_degrees();
            let a = ((raw % 90.0) + 90.0) % 90.0;
            if a > 14.0 && a < 76.0 {
                return false;
            }
        }
        true
    }

    pub fn rdp(pts: &[(f32, f32)], eps: f32) -> Vec<(f32, f32)> {
        if pts.len() < 3 {
            return pts.to_vec();
        }
        let mut max_d = 0.0_f32;
        let mut idx = 0usize;
        let (ax, ay) = pts[0];
        let (bx, by) = pts[pts.len() - 1];
        for (i, &(px, py)) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
            let d = Geo::point_seg_dist_sq(px, py, ax, ay, bx, by).sqrt();
            if d > max_d {
                max_d = d;
                idx = i;
            }
        }
        if max_d <= eps {
            return vec![pts[0], pts[pts.len() - 1]];
        }
        let mut left = Self::rdp(&pts[..=idx], eps);
        let right = Self::rdp(&pts[idx..], eps);
        left.pop();
        left.extend(right);
        left
    }
}
