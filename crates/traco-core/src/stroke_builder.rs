use std::f32::consts::PI;

use crate::geometry::Geo;
use crate::model::{Stroke, StrokeStyle};

/// Filtro One-Euro para suavização adaptativa sem atraso excessivo,
/// espelhando `app.traco.core.ink.OneEuroFilter`.
#[derive(Debug, Clone)]
pub struct OneEuroFilter {
    pub min_cutoff: f32,
    pub beta: f32,
    d_cutoff: f32,
    initialized: bool,
    prev: f32,
    d_prev: f32,
}

impl OneEuroFilter {
    pub fn new(min_cutoff: f32, beta: f32, d_cutoff: f32) -> Self {
        Self {
            min_cutoff,
            beta,
            d_cutoff,
            initialized: false,
            prev: 0.0,
            d_prev: 0.0,
        }
    }

    #[inline]
    fn alpha(cutoff: f32, dt: f32) -> f32 {
        let tau = 1.0 / (2.0 * PI * cutoff);
        1.0 / (1.0 + tau / dt)
    }

    pub fn filter(&mut self, x: f32, dt: f32) -> f32 {
        if !self.initialized {
            self.initialized = true;
            self.prev = x;
            self.d_prev = 0.0;
            return x;
        }
        let dx = (x - self.prev) / dt;
        let edx = self.d_prev + Self::alpha(self.d_cutoff, dt) * (dx - self.d_prev);
        let cutoff = self.min_cutoff + self.beta * edx.abs();
        let r = self.prev + Self::alpha(cutoff, dt) * (x - self.prev);
        self.prev = r;
        self.d_prev = edx;
        r
    }
}

/// Construtor incremental de traço ativo com filtro One-Euro, suavização de pressão
/// e descarte de fish-hook ao levantar a ponta, espelhando `StrokeBuilder`.
#[derive(Debug, Clone)]
pub struct StrokeBuilder {
    pub style: StrokeStyle,
    pub created_at: i64,
    pub xs: Vec<f32>,
    pub ys: Vec<f32>,
    pub ps: Vec<f32>,
    pub ts: Vec<i32>,
    safe_scale: f32,
    smoothing: f32,
    min_dist: f32,
    fx: OneEuroFilter,
    fy: OneEuroFilter,
    ema_x: f32,
    ema_y: f32,
    ema_init: bool,
    start_time: i64,
    last_time: i64,
    smoothed_pressure: f32,
    last_raw_x: f32,
    last_raw_y: f32,
    last_raw_p: f32,
    has_raw: bool,
}

impl StrokeBuilder {
    pub fn new(style: StrokeStyle, smoothing: f32, created_at: i64, view_scale: f32) -> Self {
        let safe_scale = view_scale.clamp(0.2, 16.0);
        let s = smoothing.clamp(0.0, 1.0);
        // One-Euro com cutoff calibrado para unidades de documento (página A4 = 2100u):
        // s=0 -> praticamente bruto; s=1 -> estabilização suave de caligrafia sem atraso travado.
        let min_cutoff = 30.0 - 27.5 * s; // 30 Hz -> 2.5 Hz
        let beta = (0.008 * (1.0 - 0.85 * s)).max(0.0005);
        let min_dist = ((0.35 + 1.8 * s) / safe_scale).clamp(0.05, 4.0);
        Self {
            style,
            created_at,
            xs: Vec::with_capacity(256),
            ys: Vec::with_capacity(256),
            ps: Vec::with_capacity(256),
            ts: Vec::with_capacity(256),
            safe_scale,
            smoothing: s,
            min_dist,
            fx: OneEuroFilter::new(min_cutoff, beta, 1.0),
            fy: OneEuroFilter::new(min_cutoff, beta, 1.0),
            ema_x: 0.0,
            ema_y: 0.0,
            ema_init: false,
            start_time: -1,
            last_time: -1,
            smoothed_pressure: -1.0,
            last_raw_x: 0.0,
            last_raw_y: 0.0,
            last_raw_p: 0.5,
            has_raw: false,
        }
    }

    pub fn count(&self) -> usize {
        self.xs.len()
    }

    pub fn add(&mut self, x: f32, y: f32, pressure: f32, time_ms: i64) {
        let p = pressure.clamp(0.0, 1.0);
        let dt = if self.start_time < 0 {
            self.start_time = time_ms;
            self.last_time = time_ms;
            1.0 / 240.0
        } else {
            let raw_dt = (time_ms - self.last_time) as f32 / 1000.0;
            self.last_time = time_ms;
            if raw_dt <= 0.0 {
                1.0 / 480.0
            } else if raw_dt > 0.1 {
                0.1
            } else {
                raw_dt
            }
        };

        self.last_raw_x = x;
        self.last_raw_y = y;
        self.last_raw_p = p;
        self.has_raw = true;

        let (fx, fy) = if self.smoothing <= 0.01 {
            (x, y)
        } else {
            let ox = self.fx.filter(x, dt);
            let oy = self.fy.filter(y, dt);
            // Estabilização exponencial independente de FPS (tau até 65ms em s=1.0)
            let tau = 0.002 + 0.063 * self.smoothing * self.smoothing;
            let alpha = 1.0 - (-dt / tau).exp();
            if !self.ema_init {
                self.ema_x = ox;
                self.ema_y = oy;
                self.ema_init = true;
            } else {
                self.ema_x += alpha * (ox - self.ema_x);
                self.ema_y += alpha * (oy - self.ema_y);
            }
            (self.ema_x, self.ema_y)
        };

        if self.smoothed_pressure < 0.0 {
            self.smoothed_pressure = p;
        } else {
            self.smoothed_pressure += 0.50 * (p - self.smoothed_pressure);
        }

        let n = self.xs.len();
        if n > 0 {
            let d2 = Geo::dist_sq(self.xs[n - 1], self.ys[n - 1], fx, fy);
            if d2 < self.min_dist * self.min_dist {
                return;
            }
        }

        self.xs.push(fx);
        self.ys.push(fy);
        self.ps.push(self.smoothed_pressure);
        self.ts.push((time_ms - self.start_time).max(0) as i32);
    }

    pub fn finish(&mut self, id: i64, z: i64) -> Option<Stroke> {
        if self.xs.is_empty() && !self.has_raw {
            return None;
        }

        let n = self.xs.len();
        let should_append_tail = if n == 0 {
            true
        } else {
            let tail_d2 = Geo::dist_sq(
                self.xs[n - 1],
                self.ys[n - 1],
                self.last_raw_x,
                self.last_raw_y,
            );
            if tail_d2 <= self.min_dist * self.min_dist {
                false
            } else if n >= 3 {
                let max_hook = 2.5 / self.safe_scale;
                let prev_dx = self.xs[n - 1] - self.xs[n - 2];
                let prev_dy = self.ys[n - 1] - self.ys[n - 2];
                let tail_dx = self.last_raw_x - self.xs[n - 1];
                let tail_dy = self.last_raw_y - self.ys[n - 1];
                let dot = prev_dx * tail_dx + prev_dy * tail_dy;
                !(tail_d2 < max_hook * max_hook && dot < 0.0)
            } else {
                true
            }
        };

        if should_append_tail && self.has_raw {
            let tail_p = if self.smoothed_pressure < 0.0 {
                self.last_raw_p
            } else {
                self.smoothed_pressure * 0.85
            };
            self.xs.push(self.last_raw_x);
            self.ys.push(self.last_raw_y);
            self.ps.push(tail_p);
            self.ts
                .push((self.last_time - self.start_time).max(0) as i32);
        }

        if self.xs.is_empty() {
            return None;
        }

        // Passo leve de suavização Laplaciana ponderada preservando início e fim (O(n), zero jitter)
        if self.smoothing >= 0.15 && self.xs.len() >= 4 {
            let passes = if self.smoothing >= 0.75 {
                3
            } else if self.smoothing >= 0.45 {
                2
            } else {
                1
            };
            let w = (0.18 + 0.28 * self.smoothing).min(0.46);
            let n = self.xs.len();
            for _ in 0..passes {
                let mut prev_x = self.xs[0];
                let mut prev_y = self.ys[0];
                for i in 1..(n - 1) {
                    let cur_x = self.xs[i];
                    let cur_y = self.ys[i];
                    let avg_x = 0.5 * (prev_x + self.xs[i + 1]);
                    let avg_y = 0.5 * (prev_y + self.ys[i + 1]);
                    self.xs[i] = cur_x + w * (avg_x - cur_x);
                    self.ys[i] = cur_y + w * (avg_y - cur_y);
                    prev_x = cur_x;
                    prev_y = cur_y;
                }
            }
        }

        Some(Stroke::new(
            id,
            z,
            self.style,
            self.xs.clone(),
            self.ys.clone(),
            self.ps.clone(),
            self.ts.clone(),
            self.created_at,
        ))
    }
}
