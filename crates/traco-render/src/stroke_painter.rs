use std::f32::consts::PI;
use std::num::NonZeroUsize;

use lru::LruCache;
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, LineCap, LineJoin, Paint, Path, PathBuilder,
    Pattern, Pixmap, PixmapMut, SpreadMode, Stroke as SkiaStroke, StrokeDash, Transform,
};
use traco_core::geometry::{CurveSampler, SampleBuffer};
use traco_core::model::{RenderMode, Stroke, StrokeStyle, StrokeWidth};

use crate::argb_to_color;

const COMMITTED_STEP: f32 = 0.65;
const CORNER_COS: f32 = 0.84;
const MAX_CACHE_BYTES: usize = 40 * 1024 * 1024; // 40 MiB

struct CachedPath {
    path: Path,
    bytes: usize,
}

/// Pintor vetorial de traços (ao vivo e consolidado com cache LRU 40 MiB),
/// espelhando `render/StrokePainter.kt`.
pub struct StrokePainter {
    cache: LruCache<u64, CachedPath>,
    cache_bytes: usize,
    pencil_tile: Pixmap,
    widths_buf: Vec<f32>,
    samples_buf: SampleBuffer,
    clean_x: Vec<f32>,
    clean_y: Vec<f32>,
    clean_r: Vec<f32>,
    seg_nx: Vec<f32>,
    seg_ny: Vec<f32>,
}

impl Default for StrokePainter {
    fn default() -> Self {
        Self::new()
    }
}

impl StrokePainter {
    pub fn new() -> Self {
        Self {
            cache: LruCache::new(NonZeroUsize::new(8192).unwrap_or(NonZeroUsize::MIN)),
            cache_bytes: 0,
            pencil_tile: build_pencil_grain_tile(),
            widths_buf: Vec::with_capacity(256),
            samples_buf: SampleBuffer::with_capacity(512),
            clean_x: Vec::with_capacity(512),
            clean_y: Vec::with_capacity(512),
            clean_r: Vec::with_capacity(512),
            seg_nx: Vec::with_capacity(512),
            seg_ny: Vec::with_capacity(512),
        }
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
        self.cache_bytes = 0;
    }

    #[inline]
    pub fn step_for(scale: f32) -> f32 {
        (1.1 / scale.max(0.1)).clamp(0.08, 1.5)
    }

    /// Desenha traço ao vivo diretamente no Pixmap com a transformação da página.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_live(
        &mut self,
        pixmap: &mut PixmapMut<'_>,
        transform: Transform,
        clip: Option<&tiny_skia::Mask>,
        style: &StrokeStyle,
        xs: &[f32],
        ys: &[f32],
        ps: &[f32],
        n: usize,
        scale: f32,
    ) {
        if n == 0 {
            return;
        }
        let step = Self::step_for(scale);
        let profile = style.pen.profile();

        if style.dash != 0 {
            if let Some(path) = self.build_smooth_stroke_path(xs, ys, n, step) {
                self.stroke_dashed(pixmap, &path, style, transform, clip);
            }
            return;
        }

        match profile.mode {
            RenderMode::Uniform => {
                if let Some(path) = self.build_smooth_stroke_path(xs, ys, n, step) {
                    self.stroke_uniform(pixmap, &path, style, transform, clip);
                }
            }
            RenderMode::Variable => {
                StrokeWidth::compute(style, xs, ys, ps, n, &mut self.widths_buf, true);
                CurveSampler::sample(xs, ys, &self.widths_buf, n, step, &mut self.samples_buf, 0);
                if let Some((path, _)) = self.build_ribbon_path() {
                    self.fill_variable(pixmap, &path, style, transform, clip);
                }
            }
        }
    }

    /// Desenha traço consolidado usando o cache LRU de 40 MiB (passo fixo 0.65).
    pub fn draw_committed(
        &mut self,
        pixmap: &mut PixmapMut<'_>,
        transform: Transform,
        clip: Option<&tiny_skia::Mask>,
        s: &Stroke,
        key: u64,
    ) {
        let style = &s.style;
        let profile = style.pen.profile();

        if let Some(entry) = self.cache.get(&key) {
            let path = entry.path.clone();
            self.render_path(pixmap, &path, style, profile.mode, transform, clip);
            return;
        }

        let built = if style.dash != 0 || profile.mode == RenderMode::Uniform {
            self.build_smooth_stroke_path(&s.xs, &s.ys, s.len(), COMMITTED_STEP)
                .map(|p| {
                    let bytes = 64 + p.len() * 16;
                    (p, bytes)
                })
        } else {
            StrokeWidth::compute(
                style,
                &s.xs,
                &s.ys,
                &s.ps,
                s.len(),
                &mut self.widths_buf,
                false,
            );
            CurveSampler::sample(
                &s.xs,
                &s.ys,
                &self.widths_buf,
                s.len(),
                COMMITTED_STEP,
                &mut self.samples_buf,
                0,
            );
            self.build_ribbon_path()
        };

        if let Some((path, bytes)) = built {
            self.render_path(pixmap, &path, style, profile.mode, transform, clip);
            self.insert_cache(key, CachedPath { path, bytes });
        }
    }

    /// Constrói o Path consolidado para exportação vetorial (PDF).
    pub fn build_committed_path(&mut self, s: &Stroke) -> Option<(Path, bool)> {
        let style = &s.style;
        let profile = style.pen.profile();
        if style.dash != 0 || profile.mode == RenderMode::Uniform {
            self.build_smooth_stroke_path(&s.xs, &s.ys, s.len(), COMMITTED_STEP)
                .map(|p| (p, false))
        } else {
            StrokeWidth::compute(
                style,
                &s.xs,
                &s.ys,
                &s.ps,
                s.len(),
                &mut self.widths_buf,
                false,
            );
            CurveSampler::sample(
                &s.xs,
                &s.ys,
                &self.widths_buf,
                s.len(),
                COMMITTED_STEP,
                &mut self.samples_buf,
                0,
            );
            self.build_ribbon_path().map(|(p, _)| (p, true))
        }
    }

    fn insert_cache(&mut self, key: u64, entry: CachedPath) {
        self.cache_bytes += entry.bytes;
        if let Some(old) = self.cache.put(key, entry) {
            self.cache_bytes = self.cache_bytes.saturating_sub(old.bytes);
        }
        while self.cache_bytes > MAX_CACHE_BYTES {
            if let Some((_, evicted)) = self.cache.pop_lru() {
                self.cache_bytes = self.cache_bytes.saturating_sub(evicted.bytes);
            } else {
                break;
            }
        }
    }

    fn render_path(
        &self,
        pixmap: &mut PixmapMut<'_>,
        path: &Path,
        style: &StrokeStyle,
        mode: RenderMode,
        transform: Transform,
        clip: Option<&tiny_skia::Mask>,
    ) {
        if style.dash != 0 {
            self.stroke_dashed(pixmap, path, style, transform, clip);
        } else if mode == RenderMode::Uniform {
            self.stroke_uniform(pixmap, path, style, transform, clip);
        } else {
            self.fill_variable(pixmap, path, style, transform, clip);
        }
    }

    fn fill_variable(
        &self,
        pixmap: &mut PixmapMut<'_>,
        path: &Path,
        style: &StrokeStyle,
        transform: Transform,
        clip: Option<&tiny_skia::Mask>,
    ) {
        let profile = style.pen.profile();
        let mut paint = Paint {
            anti_alias: true,
            blend_mode: BlendMode::SourceOver,
            ..Paint::default()
        };
        if profile.textured {
            // Tinge o padrão procedural de lápis com a cor do traço
            let tinted = tint_pencil_tile(&self.pencil_tile, style.color);
            paint.shader = Pattern::new(
                tinted.as_ref(),
                SpreadMode::Repeat,
                FilterQuality::Bilinear,
                1.0,
                Transform::identity(),
            );
            pixmap.fill_path(path, &paint, FillRule::Winding, transform, clip);
        } else {
            paint.set_color(argb_to_color(style.color));
            pixmap.fill_path(path, &paint, FillRule::Winding, transform, clip);
        }
    }

    fn stroke_uniform(
        &self,
        pixmap: &mut PixmapMut<'_>,
        path: &Path,
        style: &StrokeStyle,
        transform: Transform,
        clip: Option<&tiny_skia::Mask>,
    ) {
        let mut paint = Paint {
            anti_alias: true,
            blend_mode: BlendMode::Multiply,
            ..Paint::default()
        };
        paint.set_color(argb_to_color(style.color));
        let stroke = SkiaStroke {
            width: style.width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..SkiaStroke::default()
        };
        pixmap.stroke_path(path, &paint, &stroke, transform, clip);
    }

    fn stroke_dashed(
        &self,
        pixmap: &mut PixmapMut<'_>,
        path: &Path,
        style: &StrokeStyle,
        transform: Transform,
        clip: Option<&tiny_skia::Mask>,
    ) {
        let mut paint = Paint {
            anti_alias: true,
            blend_mode: BlendMode::SourceOver,
            ..Paint::default()
        };
        paint.set_color(argb_to_color(style.color));
        let w = style.width.max(1.0);
        let dash = if style.dash == 2 {
            StrokeDash::new(vec![0.01, w * 2.4], 0.0)
        } else {
            StrokeDash::new(vec![w * 3.2, w * 2.6], 0.0)
        };
        let stroke = SkiaStroke {
            width: style.width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            dash,
            ..SkiaStroke::default()
        };
        pixmap.stroke_path(path, &paint, &stroke, transform, clip);
    }

    fn build_smooth_stroke_path(
        &mut self,
        xs: &[f32],
        ys: &[f32],
        n: usize,
        step: f32,
    ) -> Option<Path> {
        if n == 0 {
            return None;
        }
        let mut pb = PathBuilder::new();
        if n == 1 {
            pb.move_to(xs[0], ys[0]);
            pb.line_to(xs[0] + 0.05, ys[0]);
            return pb.finish();
        }
        self.widths_buf.clear();
        self.widths_buf.resize(n, 1.0);
        CurveSampler::sample(xs, ys, &self.widths_buf, n, step, &mut self.samples_buf, 0);
        if self.samples_buf.is_empty() {
            return None;
        }
        pb.move_to(self.samples_buf.xs[0], self.samples_buf.ys[0]);
        for i in 1..self.samples_buf.len() {
            pb.line_to(self.samples_buf.xs[i], self.samples_buf.ys[i]);
        }
        pb.finish()
    }

    fn build_ribbon_path(&mut self) -> Option<(Path, usize)> {
        let n = self.samples_buf.len();
        if n == 0 {
            return None;
        }
        self.clean_x.clear();
        self.clean_y.clear();
        self.clean_r.clear();

        for i in 0..n {
            let x = self.samples_buf.xs[i];
            let y = self.samples_buf.ys[i];
            let r = (self.samples_buf.ws[i] * 0.5).max(0.08);
            if let Some(last_idx) = self.clean_x.len().checked_sub(1) {
                let dx = x - self.clean_x[last_idx];
                let dy = y - self.clean_y[last_idx];
                if dx * dx + dy * dy < 1e-4 {
                    if r > self.clean_r[last_idx] {
                        self.clean_r[last_idx] = r;
                    }
                    continue;
                }
            }
            self.clean_x.push(x);
            self.clean_y.push(y);
            self.clean_r.push(r);
        }

        let m = self.clean_x.len();
        if m == 0 {
            return None;
        }

        let mut pb = PathBuilder::new();
        let mut verts = 0usize;

        if m == 1 {
            verts += add_circle_poly(&mut pb, self.clean_x[0], self.clean_y[0], self.clean_r[0]);
            return pb.finish().map(|p| (p, 64 + verts * 16));
        }

        self.seg_nx.clear();
        self.seg_ny.clear();
        for i in 0..(m - 1) {
            let dx = self.clean_x[i + 1] - self.clean_x[i];
            let dy = self.clean_y[i + 1] - self.clean_y[i];
            let len = dx.hypot(dy).max(1e-6);
            self.seg_nx.push(-dy / len);
            self.seg_ny.push(dx / len);
        }

        let mut run_start = 0usize;
        for seg in 1..(m - 1) {
            let dot = self.seg_nx[seg - 1] * self.seg_nx[seg]
                + self.seg_ny[seg - 1] * self.seg_ny[seg];
            if dot < CORNER_COS {
                verts += self.emit_ribbon_run(&mut pb, run_start, seg);
                run_start = seg;
            }
        }
        verts += self.emit_ribbon_run(&mut pb, run_start, m - 1);

        pb.finish().map(|p| (p, 64 + verts * 16))
    }

    fn emit_ribbon_run(&self, pb: &mut PathBuilder, s: usize, e: usize) -> usize {
        if e <= s {
            return 0;
        }
        let count = e - s + 1;
        let mut rx = Vec::with_capacity(count);
        let mut ry = Vec::with_capacity(count);
        let mut lx = Vec::with_capacity(count);
        let mut ly = Vec::with_capacity(count);

        for i in s..=e {
            let (nx, ny, miter) = if i == s {
                (self.seg_nx[s], self.seg_ny[s], 1.0_f32)
            } else if i == e {
                (self.seg_nx[e - 1], self.seg_ny[e - 1], 1.0_f32)
            } else {
                let ax = self.seg_nx[i - 1] + self.seg_nx[i];
                let ay = self.seg_ny[i - 1] + self.seg_ny[i];
                let len = ax.hypot(ay);
                if len > 1e-4 {
                    let ux = ax / len;
                    let uy = ay / len;
                    let dot = (ux * self.seg_nx[i] + uy * self.seg_ny[i]).max(0.5);
                    (ux, uy, (1.0 / dot).min(1.25))
                } else {
                    (self.seg_nx[i], self.seg_ny[i], 1.0)
                }
            };
            let r = self.clean_r[i] * miter;
            let cx = self.clean_x[i];
            let cy = self.clean_y[i];
            rx.push(cx - nx * r);
            ry.push(cy - ny * r);
            lx.push(cx + nx * r);
            ly.push(cy + ny * r);
        }

        let mut verts = 0usize;
        pb.move_to(rx[0], ry[0]);
        verts += 1;
        for i in 1..count {
            pb.line_to(rx[i], ry[i]);
            verts += 1;
        }

        // Tampa semicircular frontal em `e` (de -N para +N passando pela frente, sentido horário em Y-down)
        let re = self.clean_r[e];
        let nx_e = self.seg_nx[e - 1];
        let ny_e = self.seg_ny[e - 1];
        let a_start = (-ny_e).atan2(-nx_e);
        let cap_e = ((PI * re / 0.9).ceil() as usize).clamp(6, 24);
        for k in 1..cap_e {
            let a = a_start + PI * (k as f32 / cap_e as f32);
            pb.line_to(
                self.clean_x[e] + re * a.cos(),
                self.clean_y[e] + re * a.sin(),
            );
            verts += 1;
        }

        for i in (0..count).rev() {
            pb.line_to(lx[i], ly[i]);
            verts += 1;
        }

        // Tampa semicircular traseira em `s` (de +N para -N passando por trás, sentido horário em Y-down)
        let rs = self.clean_r[s];
        let nx_s = self.seg_nx[s];
        let ny_s = self.seg_ny[s];
        let a_back = ny_s.atan2(nx_s);
        let cap_s = ((PI * rs / 0.9).ceil() as usize).clamp(6, 24);
        for k in 1..cap_s {
            let a = a_back + PI * (k as f32 / cap_s as f32);
            pb.line_to(
                self.clean_x[s] + rs * a.cos(),
                self.clean_y[s] + rs * a.sin(),
            );
            verts += 1;
        }

        pb.close();
        verts
    }
}

fn add_circle_poly(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32) -> usize {
    let segs = ((2.0 * PI * r / 0.9).ceil() as usize).clamp(10, 40);
    for i in 0..segs {
        let a = 2.0 * PI * (i as f32) / (segs as f32);
        let x = cx + r * a.cos();
        let y = cy + r * a.sin();
        if i == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    segs
}

/// Gera textura procedural 128×128 de grafite/lápis (mesma grade 17×17 bilinear + ruído),
/// espelhando `pencilShader` em `StrokePainter.kt`.
fn build_pencil_grain_tile() -> Pixmap {
    let mut pm = Pixmap::new(128, 128).expect("128x128 pixmap");
    let mut seed: u64 = 7;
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
    let data = pm.data_mut();
    for y in 0..128usize {
        let gy = y as f32 / 8.0;
        let y0 = gy as usize;
        let fy = gy - y0 as f32;
        for x in 0..128usize {
            let gx = x as f32 / 8.0;
            let x0 = gx as usize;
            let fx = gx - x0 as f32;
            let a = grid[y0][x0] + (grid[y0][x0 + 1] - grid[y0][x0]) * fx;
            let b = grid[y0 + 1][x0] + (grid[y0 + 1][x0 + 1] - grid[y0 + 1][x0]) * fx;
            let c = a + (b - a) * fy;
            let grain = (135.0 + c * 60.0 + next_f32() * 60.0).clamp(90.0, 255.0) as u8;
            let idx = (y * 128 + x) * 4;
            data[idx] = grain;
            data[idx + 1] = grain;
            data[idx + 2] = grain;
            data[idx + 3] = grain;
        }
    }
    pm
}

fn tint_pencil_tile(mask: &Pixmap, argb: u32) -> Pixmap {
    let mut out = Pixmap::new(128, 128).expect("128x128");
    let c = argb_to_color(argb);
    let r = c.red();
    let g = c.green();
    let b = c.blue();
    let base_a = c.alpha();
    let src = mask.data();
    let dst = out.data_mut();
    for i in 0..(128 * 128) {
        let idx = i * 4;
        let ga = (src[idx + 3] as f32 / 255.0) * base_a;
        let a = (ga * 255.0).round() as u8;
        // Premultiplied RGBA
        dst[idx] = (r * ga * 255.0).round() as u8;
        dst[idx + 1] = (g * ga * 255.0).round() as u8;
        dst[idx + 2] = (b * ga * 255.0).round() as u8;
        dst[idx + 3] = a;
    }
    out
}

#[allow(dead_code)]
fn _unused(_: Color) {}
