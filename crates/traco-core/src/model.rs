use std::cell::RefCell;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderMode {
    Variable,
    Uniform,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PenProfile {
    pub pressure_weight: f32,
    pub min_factor: f32,
    pub nib: bool,
    pub mode: RenderMode,
    pub textured: bool,
}

/// Tipos de caneta (6), espelhando `app.traco.core.ink.PenType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PenType {
    Ballpoint = 0,
    Fountain = 1,
    Pencil = 2,
    Highlighter = 3,
    Brush = 4,
    Fineliner = 5,
}

impl PenType {
    pub const ALL: &'static [PenType] = &[
        PenType::Ballpoint,
        PenType::Fountain,
        PenType::Pencil,
        PenType::Highlighter,
        PenType::Brush,
        PenType::Fineliner,
    ];

    pub const WRITING_PENS: &'static [PenType] = &[
        PenType::Fountain,
        PenType::Ballpoint,
        PenType::Brush,
        PenType::Pencil,
        PenType::Fineliner,
    ];

    pub const fn id(self) -> i32 {
        self as i32
    }

    pub const fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Ballpoint,
            1 => Self::Fountain,
            2 => Self::Pencil,
            3 => Self::Highlighter,
            4 => Self::Brush,
            5 => Self::Fineliner,
            _ => Self::Ballpoint,
        }
    }

    pub const fn profile(self) -> PenProfile {
        match self {
            Self::Ballpoint => PenProfile {
                pressure_weight: 0.42,
                min_factor: 0.55,
                nib: false,
                mode: RenderMode::Variable,
                textured: false,
            },
            Self::Fountain => PenProfile {
                pressure_weight: 0.92,
                min_factor: 0.24,
                nib: true,
                mode: RenderMode::Variable,
                textured: false,
            },
            Self::Pencil => PenProfile {
                pressure_weight: 0.35,
                min_factor: 0.62,
                nib: false,
                mode: RenderMode::Variable,
                textured: true,
            },
            Self::Highlighter => PenProfile {
                pressure_weight: 0.0,
                min_factor: 1.0,
                nib: false,
                mode: RenderMode::Uniform,
                textured: false,
            },
            Self::Brush => PenProfile {
                pressure_weight: 1.0,
                min_factor: 0.14,
                nib: false,
                mode: RenderMode::Variable,
                textured: false,
            },
            Self::Fineliner => PenProfile {
                pressure_weight: 0.0,
                min_factor: 1.0,
                nib: false,
                mode: RenderMode::Variable,
                textured: false,
            },
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fountain => "Caneta Tinteiro",
            Self::Ballpoint => "Caneta Esferográfica",
            Self::Brush => "Caneta Pincel",
            Self::Pencil => "Lápis",
            Self::Fineliner => "Caneta Técnica",
            Self::Highlighter => "Marcador de Texto",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Fountain => "Tinteiro",
            Self::Ballpoint => "Esferográfica",
            Self::Brush => "Pincel",
            Self::Pencil => "Lápis",
            Self::Fineliner => "Técnica",
            Self::Highlighter => "Marcador",
        }
    }
}

/// Estilo de traço, espelhando `StrokeStyle`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeStyle {
    pub pen: PenType,
    /// ARGB 32-bit (0xAARRGGBB), idêntico ao Android Color Int.
    pub color: u32,
    pub width: f32,
    pub pressure_gamma: f32,
    /// 0 = contínuo, 1 = tracejado, 2 = pontilhado
    pub dash: u8,
    /// 0 = arredondado, 1 = ponta fina afilada
    pub tip_sharpness: f32,
    /// -1 = padrão do perfil, 0 = redonda, 1 = pena achatada itálica
    pub tip_flatness: f32,
}

impl StrokeStyle {
    pub const fn new(pen: PenType, color: u32, width: f32) -> Self {
        Self {
            pen,
            color,
            width,
            pressure_gamma: 1.0,
            dash: 0,
            tip_sharpness: 0.5,
            tip_flatness: -1.0,
        }
    }
}

/// Caixa delimitadora AABB, espelhando `app.traco.core.ink.Box`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectBox {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl RectBox {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn width(self) -> f32 {
        self.right - self.left
    }

    pub const fn height(self) -> f32 {
        self.bottom - self.top
    }

    pub const fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    pub const fn intersects(self, o: Self) -> bool {
        self.left <= o.right && self.right >= o.left && self.top <= o.bottom && self.bottom >= o.top
    }

    pub fn union(self, o: Self) -> Self {
        Self {
            left: self.left.min(o.left),
            top: self.top.min(o.top),
            right: self.right.max(o.right),
            bottom: self.bottom.max(o.bottom),
        }
    }

    pub const fn inflate(self, d: f32) -> Self {
        Self {
            left: self.left - d,
            top: self.top - d,
            right: self.right + d,
            bottom: self.bottom + d,
        }
    }

    pub const fn contains(self, x: f32, y: f32) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }

    pub fn of_segment(ax: f32, ay: f32, bx: f32, by: f32, r: f32) -> Self {
        Self {
            left: ax.min(bx) - r,
            top: ay.min(by) - r,
            right: ax.max(bx) + r,
            bottom: ay.max(by) + r,
        }
    }

    pub const fn translate(self, dx: f32, dy: f32) -> Self {
        Self {
            left: self.left + dx,
            top: self.top + dy,
            right: self.right + dx,
            bottom: self.bottom + dy,
        }
    }
}

/// Traço vetorial imutável, espelhando `app.traco.core.ink.Stroke`.
#[derive(Debug, Clone)]
pub struct Stroke {
    pub id: i64,
    pub z: i64,
    pub style: StrokeStyle,
    pub xs: Vec<f32>,
    pub ys: Vec<f32>,
    pub ps: Vec<f32>,
    pub ts: Vec<i32>,
    pub created_at: i64,
    pub bounds: RectBox,
}

impl Stroke {
    pub fn new(
        id: i64,
        z: i64,
        style: StrokeStyle,
        xs: Vec<f32>,
        ys: Vec<f32>,
        ps: Vec<f32>,
        ts: Vec<i32>,
        created_at: i64,
    ) -> Self {
        debug_assert!(!xs.is_empty());
        debug_assert_eq!(xs.len(), ys.len());
        debug_assert_eq!(xs.len(), ps.len());
        debug_assert_eq!(xs.len(), ts.len());

        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for (&x, &y) in xs.iter().zip(ys.iter()) {
            if x < min_x {
                min_x = x;
            }
            if y < min_y {
                min_y = y;
            }
            if x > max_x {
                max_x = x;
            }
            if y > max_y {
                max_y = y;
            }
        }
        let pad = style.width * 0.5 + 1.0;
        let bounds = RectBox::new(min_x - pad, min_y - pad, max_x + pad, max_y + pad);
        Self {
            id,
            z,
            style,
            xs,
            ys,
            ps,
            ts,
            created_at,
            bounds,
        }
    }

    pub fn len(&self) -> usize {
        self.xs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.xs.is_empty()
    }

    pub fn max_half_width(&self) -> f32 {
        self.style.width * 0.5 + 0.5
    }

    pub fn copy_with_points(
        &self,
        new_id: i64,
        xs: Vec<f32>,
        ys: Vec<f32>,
        ps: Vec<f32>,
        ts: Vec<i32>,
    ) -> Self {
        Self::new(new_id, self.z, self.style, xs, ys, ps, ts, self.created_at)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn transformed(
        &self,
        new_id: i64,
        new_z: Option<i64>,
        dx: f32,
        dy: f32,
        scale_x: f32,
        scale_y: f32,
        pivot_x: f32,
        pivot_y: f32,
        angle_rad: f32,
        new_color: Option<u32>,
    ) -> Self {
        let n = self.xs.len();
        let mut nxs = Vec::with_capacity(n);
        let mut nys = Vec::with_capacity(n);
        let has_rot = angle_rad.abs() > 1e-6;
        let cos_a = angle_rad.cos();
        let sin_a = angle_rad.sin();

        for i in 0..n {
            let sx = (self.xs[i] - pivot_x) * scale_x;
            let sy = (self.ys[i] - pivot_y) * scale_y;
            let (rx, ry) = if has_rot {
                (sx * cos_a - sy * sin_a, sx * sin_a + sy * cos_a)
            } else {
                (sx, sy)
            };
            nxs.push(pivot_x + rx + dx);
            nys.push(pivot_y + ry + dy);
        }

        let width_scale = (scale_x * scale_y).abs().sqrt().clamp(0.25, 6.0);
        let mut style = self.style;
        style.width = (style.width * width_scale).clamp(1.0, 240.0);
        if let Some(c) = new_color {
            style.color = c;
        }

        Self::new(
            new_id,
            new_z.unwrap_or(self.z),
            style,
            nxs,
            nys,
            self.ps.clone(),
            self.ts.clone(),
            self.created_at,
        )
    }
}

/// Imagem inserida na página, espelhando `PageImage`.
#[derive(Debug, Clone, PartialEq)]
pub struct PageImage {
    pub id: i64,
    pub z: i64,
    pub file_name: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub rotation_deg: f32,
    pub alpha: f32,
    pub created_at: i64,
}

impl PageImage {
    pub fn center_x(&self) -> f32 {
        self.x + self.width * 0.5
    }

    pub fn center_y(&self) -> f32 {
        self.y + self.height * 0.5
    }

    pub fn bounds(&self) -> RectBox {
        if self.rotation_deg.abs() < 0.01 {
            return RectBox::new(self.x, self.y, self.x + self.width, self.y + self.height);
        }
        let rad = self.rotation_deg.to_radians();
        let c = rad.cos().abs();
        let s = rad.sin().abs();
        let hw = (self.width * c + self.height * s) * 0.5;
        let hh = (self.width * s + self.height * c) * 0.5;
        let cx = self.center_x();
        let cy = self.center_y();
        RectBox::new(cx - hw, cy - hh, cx + hw, cy + hh)
    }

    pub fn contains_point(&self, px: f32, py: f32, margin: f32) -> bool {
        let cx = self.center_x();
        let cy = self.center_y();
        let rad = (-self.rotation_deg).to_radians();
        let c = rad.cos();
        let s = rad.sin();
        let dx = px - cx;
        let dy = py - cy;
        let lx = dx * c - dy * s;
        let ly = dx * s + dy * c;
        let hw = self.width * 0.5 + margin;
        let hh = self.height * 0.5 + margin;
        lx.abs() <= hw && ly.abs() <= hh
    }
}

thread_local! {
    static CUM_BUF: RefCell<Vec<f32>> = RefCell::new(Vec::with_capacity(256));
}

/// Cálculo de largura por ponto (pressão, pena caligráfica 40° e afinamento Hermite),
/// espelhando `app.traco.core.ink.StrokeWidth`.
pub struct StrokeWidth;

impl StrokeWidth {
    #[inline]
    pub fn factor(profile: PenProfile, gamma: f32, pressure: f32) -> f32 {
        if profile.pressure_weight == 0.0 {
            return 1.0;
        }
        let c = pressure.clamp(0.0, 1.0).powf(gamma);
        let f = profile.min_factor + (1.0 - profile.min_factor) * c;
        1.0 - profile.pressure_weight + profile.pressure_weight * f
    }

    #[inline]
    fn smoothstep(t: f32) -> f32 {
        let x = t.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    }

    pub fn compute(
        style: &StrokeStyle,
        xs: &[f32],
        ys: &[f32],
        ps: &[f32],
        n: usize,
        out: &mut Vec<f32>,
        live: bool,
    ) {
        out.clear();
        if n == 0 {
            return;
        }
        out.resize(n, style.width);

        let profile = style.pen.profile();
        CUM_BUF.with(|cell| {
            let mut cum = cell.borrow_mut();
            cum.clear();
            cum.resize(n, 0.0);
            let mut total = 0.0_f32;
            for i in 1..n {
                let dx = xs[i] - xs[i - 1];
                let dy = ys[i] - ys[i - 1];
                total += dx.hypot(dy);
                cum[i] = total;
            }

            let flatness = if style.tip_flatness >= 0.0 {
                style.tip_flatness.clamp(0.0, 1.0)
            } else if profile.nib {
                0.65
            } else {
                0.0
            };
            let sharpness = style.tip_sharpness.clamp(0.0, 1.0);
            let is_dot = !live && total < style.width * 0.6;
            let tapers = sharpness > 0.05
                && style.pen != PenType::Fineliner
                && style.pen != PenType::Highlighter
                && !is_dot;
            let taper_len = style.width * (0.6 + 2.6 * sharpness);
            let end_taper_len = taper_len.min(total * 0.35);
            let min_tip = 1.0 - 0.7 * sharpness;
            let min_w = style.width * 0.10;

            for i in 0..n {
                let eff_p = if is_dot { ps[i].max(0.55) } else { ps[i] };
                let mut w = style.width * Self::factor(profile, style.pressure_gamma, eff_p);

                if flatness > 0.03 && n > 1 && !is_dot {
                    let a = i.saturating_sub(3);
                    let b = if live { i } else { (i + 3).min(n - 1) };
                    let a2 = if live && b == a {
                        i.saturating_sub(1)
                    } else {
                        a
                    };
                    let dx = xs[b] - xs[a2];
                    let dy = ys[b] - ys[a2];
                    let len = dx.hypot(dy);
                    if len > 1e-3 {
                        let s = ((0.766 * dx - 0.643 * dy) / len).abs();
                        let min_nib = 1.0 - 0.72 * flatness;
                        w *= min_nib + (1.0 - min_nib) * s;
                    }
                }

                if tapers {
                    let ds = cum[i];
                    if ds < taper_len && taper_len > 1e-3 {
                        w *= min_tip + (1.0 - min_tip) * Self::smoothstep(ds / taper_len);
                    }
                    if !live && end_taper_len > 1e-3 {
                        let de = total - cum[i];
                        if de < end_taper_len {
                            w *= min_tip + (1.0 - min_tip) * Self::smoothstep(de / end_taper_len);
                        }
                    }
                }

                out[i] = w.max(min_w);
            }
        });
    }
}

/// Bloco de texto vetorial posicionado em uma página (persistido em `.ink` v4 e `.journal`).
#[derive(Debug, Clone, PartialEq)]
pub struct PageText {
    pub id: i64,
    pub z: i64,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub font_size: f32,
    pub color: u32,
    pub created_at: i64,
}

impl PageText {
    pub fn bounds(&self) -> RectBox {
        let line_h = (self.font_size * 1.32).max(16.0);
        let lines = self.text.split('\n').count().max(1);
        let max_chars = self
            .text
            .split('\n')
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(1)
            .max(1);
        let est_w = (max_chars as f32 * self.font_size * 0.58 + 20.0).max(80.0);
        let w = if self.width > 1.0 {
            self.width.max(est_w.min(self.width))
        } else {
            est_w
        };
        let h = (lines as f32 * line_h + 10.0).max(line_h + 8.0);
        RectBox::new(self.x, self.y, self.x + w, self.y + h)
    }

    pub fn contains_point(&self, px: f32, py: f32, margin: f32) -> bool {
        self.bounds().inflate(margin).contains(px, py)
    }

    pub fn translate(&self, dx: f32, dy: f32) -> Self {
        let mut copy = self.clone();
        copy.x += dx;
        copy.y += dy;
        copy
    }
}
