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
    min_dist: f32,
    fx: OneEuroFilter,
    fy: OneEuroFilter,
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
        // Calibração responsiva para PC (mouse / mesa digitalizadora): suaviza tremor sem atraso elástico
        let min_cutoff = 45.0 + (12.0 - 45.0) * s;
        let beta = 0.08 * safe_scale;
        let min_dist = (0.35 / safe_scale).clamp(0.05, 0.35);
        Self {
            style,
            created_at,
            xs: Vec::with_capacity(256),
            ys: Vec::with_capacity(256),
            ps: Vec::with_capacity(256),
            ts: Vec::with_capacity(256),
            safe_scale,
            min_dist,
            fx: OneEuroFilter::new(min_cutoff, beta, 1.0),
            fy: OneEuroFilter::new(min_cutoff, beta, 1.0),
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

        let fx = self.fx.filter(x, dt);
        let fy = self.fy.filter(y, dt);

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
