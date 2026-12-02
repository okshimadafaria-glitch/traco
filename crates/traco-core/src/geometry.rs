/// Utilitários geométricos 2D, espelhando `app.traco.core.ink.Geo`.
pub struct Geo;

impl Geo {
    #[inline]
    pub fn dist_sq(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        let dx = bx - ax;
        let dy = by - ay;
        dx * dx + dy * dy
    }

    #[inline]
    pub fn point_seg_dist_sq(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        let vx = bx - ax;
        let vy = by - ay;
        let l2 = vx * vx + vy * vy;
        if l2 <= 1e-12 {
            return Self::dist_sq(px, py, ax, ay);
        }
        let t = (((px - ax) * vx + (py - ay) * vy) / l2).clamp(0.0, 1.0);
        let qx = ax + t * vx;
        let qy = ay + t * vy;
        Self::dist_sq(px, py, qx, qy)
    }

    #[inline]
    fn orient(ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32) -> f32 {
        (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
    }

    #[inline]
    pub fn segments_intersect(
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        cx: f32,
        cy: f32,
        dx: f32,
        dy: f32,
    ) -> bool {
        let o1 = Self::orient(ax, ay, bx, by, cx, cy);
        let o2 = Self::orient(ax, ay, bx, by, dx, dy);
        let o3 = Self::orient(cx, cy, dx, dy, ax, ay);
        let o4 = Self::orient(cx, cy, dx, dy, bx, by);
        (o1 * o2 < 0.0) && (o3 * o4 < 0.0)
    }

    pub fn seg_seg_dist_sq(
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        cx: f32,
        cy: f32,
        dx: f32,
        dy: f32,
    ) -> f32 {
        if Self::segments_intersect(ax, ay, bx, by, cx, cy, dx, dy) {
            return 0.0;
        }
        let d1 = Self::point_seg_dist_sq(ax, ay, cx, cy, dx, dy);
        let d2 = Self::point_seg_dist_sq(bx, by, cx, cy, dx, dy);
        let d3 = Self::point_seg_dist_sq(cx, cy, ax, ay, bx, by);
        let d4 = Self::point_seg_dist_sq(dx, dy, ax, ay, bx, by);
        d1.min(d2).min(d3.min(d4))
    }
}

/// Buffer reutilizável de amostras (x, y, largura), espelhando `SampleBuffer`.
#[derive(Debug, Default, Clone)]
pub struct SampleBuffer {
    pub xs: Vec<f32>,
    pub ys: Vec<f32>,
    pub ws: Vec<f32>,
}

impl SampleBuffer {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            xs: Vec::with_capacity(cap),
            ys: Vec::with_capacity(cap),
            ws: Vec::with_capacity(cap),
        }
    }

    pub fn clear(&mut self) {
        self.xs.clear();
        self.ys.clear();
        self.ws.clear();
    }

    pub fn len(&self) -> usize {
        self.xs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.xs.is_empty()
    }

    #[inline]
    pub fn push(&mut self, x: f32, y: f32, w: f32) {
        self.xs.push(x);
        self.ys.push(y);
        self.ws.push(w);
    }
}

/// Interpolação Catmull-Rom centrípeta (α = 0.5, formulação Barry-Goldman),
/// espelhando `app.traco.core.ink.CurveSampler`.
pub struct CurveSampler;

impl CurveSampler {
    pub fn sample(
        xs: &[f32],
        ys: &[f32],
        ws: &[f32],
        n: usize,
        step: f32,
        out: &mut SampleBuffer,
        from: usize,
    ) {
        if from == 0 {
            out.clear();
        }
        if n == 0 {
            return;
        }
        if n == 1 {
            if from == 0 {
                out.push(xs[0], ys[0], ws[0]);
            }
            return;
        }

        let safe_step = step.max(0.05);
        if from == 0 {
            out.push(xs[0], ys[0], ws[0]);
        }

        for i in from..(n - 1) {
            let x1 = xs[i];
            let y1 = ys[i];
            let w1 = ws[i];
            let x2 = xs[i + 1];
            let y2 = ys[i + 1];
            let w2 = ws[i + 1];

            let seg_dist = (x2 - x1).hypot(y2 - y1);
            if seg_dist < 1e-4 {
                if i == n - 2 {
                    out.push(x2, y2, w2);
                }
                continue;
            }

            let (x0, y0) = if i == 0 {
                (2.0 * x1 - x2, 2.0 * y1 - y2)
            } else {
                (xs[i - 1], ys[i - 1])
            };
            let (x3, y3) = if i + 2 >= n {
                (2.0 * x2 - x1, 2.0 * y2 - y1)
            } else {
                (xs[i + 2], ys[i + 2])
            };

            let dt0 = Geo::dist_sq(x0, y0, x1, y1).sqrt().sqrt().max(1e-2);
            let dt1 = seg_dist.sqrt().max(1e-2);
            let dt2 = Geo::dist_sq(x2, y2, x3, y3).sqrt().sqrt().max(1e-2);

            let t0 = 0.0_f32;
            let t1 = dt0;
            let t2 = t1 + dt1;
            let t3 = t2 + dt2;

            let steps = ((seg_dist / safe_step).ceil() as usize).clamp(1, 64);

            for k in 1..=steps {
                let u = k as f32 / steps as f32;
                let su = u * u * (3.0 - 2.0 * u);
                let w = w1 + (w2 - w1) * su;

                if k == steps {
                    out.push(x2, y2, w2);
                    continue;
                }

                let t = t1 + u * (t2 - t1);

                let a1x = ((t1 - t) * x0 + (t - t0) * x1) / (t1 - t0);
                let a1y = ((t1 - t) * y0 + (t - t0) * y1) / (t1 - t0);
                let a2x = ((t2 - t) * x1 + (t - t1) * x2) / (t2 - t1);
                let a2y = ((t2 - t) * y1 + (t - t1) * y2) / (t2 - t1);
                let a3x = ((t3 - t) * x2 + (t - t2) * x3) / (t3 - t2);
                let a3y = ((t3 - t) * y2 + (t - t2) * y3) / (t3 - t2);

                let b1x = ((t2 - t) * a1x + (t - t0) * a2x) / (t2 - t0);
                let b1y = ((t2 - t) * a1y + (t - t0) * a2y) / (t2 - t0);
                let b2x = ((t3 - t) * a2x + (t - t1) * a3x) / (t3 - t1);
                let b2y = ((t3 - t) * a2y + (t - t1) * a3y) / (t3 - t1);

                let cx = ((t2 - t) * b1x + (t - t1) * b2x) / (t2 - t1);
                let cy = ((t2 - t) * b1y + (t - t1) * b2y) / (t2 - t1);

                out.push(cx, cy, w);
            }
        }
    }
}
