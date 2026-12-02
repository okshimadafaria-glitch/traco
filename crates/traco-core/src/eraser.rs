use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::geometry::Geo;
use crate::model::{RectBox, Stroke};
use crate::page_model::{Edit, PageModel};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EraserMode {
    Stroke = 0,
    Precision = 1,
}

impl EraserMode {
    pub const fn id(self) -> i32 {
        self as i32
    }

    pub const fn from_id(id: i32) -> Self {
        match id {
            1 => Self::Precision,
            _ => Self::Stroke,
        }
    }
}

/// Motor de borracha (cápsula entre eventos + corte por busca binária de 12 iterações),
/// espelhando `app.traco.core.ink.Eraser`.
pub struct Eraser;

struct Piece {
    xs: Vec<f32>,
    ys: Vec<f32>,
    ps: Vec<f32>,
    ts: Vec<i32>,
}

impl Piece {
    fn new() -> Self {
        Self {
            xs: Vec::new(),
            ys: Vec::new(),
            ps: Vec::new(),
            ts: Vec::new(),
        }
    }

    fn push(&mut self, x: f32, y: f32, p: f32, t: i32) {
        self.xs.push(x);
        self.ys.push(y);
        self.ps.push(p);
        self.ts.push(t);
    }

    fn len(&self) -> usize {
        self.xs.len()
    }
}

impl Eraser {
    pub fn hits(s: &Stroke, ax: f32, ay: f32, bx: f32, by: f32, r: f32) -> bool {
        let rr = r + s.style.width * 0.5;
        let rr2 = rr * rr;
        let n = s.len();
        if n == 1 {
            return Geo::point_seg_dist_sq(s.xs[0], s.ys[0], ax, ay, bx, by) <= rr2;
        }
        for i in 0..(n - 1) {
            if Geo::seg_seg_dist_sq(
                s.xs[i],
                s.ys[i],
                s.xs[i + 1],
                s.ys[i + 1],
                ax,
                ay,
                bx,
                by,
            ) <= rr2
            {
                return true;
            }
        }
        false
    }

    pub fn split<F>(
        s: &Stroke,
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        r: f32,
        mut new_id: F,
    ) -> Option<Vec<Stroke>>
    where
        F: FnMut() -> i64,
    {
        let rr = r + s.style.width * 0.5;
        let rr2 = rr * rr;
        let n = s.len();

        let inside = |x: f32, y: f32| Geo::point_seg_dist_sq(x, y, ax, ay, bx, by) <= rr2;

        if n == 1 {
            return if inside(s.xs[0], s.ys[0]) {
                Some(Vec::new())
            } else {
                None
            };
        }

        let mut pieces: Vec<Piece> = Vec::new();
        let mut cur: Option<Piece> = None;
        let mut touched = false;

        let mut prev_in = inside(s.xs[0], s.ys[0]);
        if !prev_in {
            let mut p = Piece::new();
            p.push(s.xs[0], s.ys[0], s.ps[0], s.ts[0]);
            cur = Some(p);
        } else {
            touched = true;
        }

        for i in 1..n {
            let x0 = s.xs[i - 1];
            let y0 = s.ys[i - 1];
            let p0 = s.ps[i - 1];
            let t0 = s.ts[i - 1];
            let x1 = s.xs[i];
            let y1 = s.ys[i];
            let p1 = s.ps[i];
            let t1 = s.ts[i];

            let seg_len = (x1 - x0).hypot(y1 - y0);
            let steps = ((seg_len / (rr * 0.5).max(0.1)).ceil() as usize).clamp(1, 128);

            let mut last_t = 0.0_f32;
            let mut last_in = prev_in;

            for step in 1..=steps {
                let t = step as f32 / steps as f32;
                let px = x0 + (x1 - x0) * t;
                let py = y0 + (y1 - y0) * t;
                let cur_in = inside(px, py);

                if cur_in != last_in {
                    touched = true;
                    let mut lo = last_t;
                    let mut hi = t;
                    for _ in 0..12 {
                        let mid = (lo + hi) * 0.5;
                        let mx = x0 + (x1 - x0) * mid;
                        let my = y0 + (y1 - y0) * mid;
                        if inside(mx, my) == last_in {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    let bt = if last_in { hi } else { lo };
                    let bxp = x0 + (x1 - x0) * bt;
                    let byp = y0 + (y1 - y0) * bt;
                    let bp = p0 + (p1 - p0) * bt;
                    let btt = (t0 as f32 + (t1 - t0) as f32 * bt).round() as i32;

                    if !last_in && cur_in {
                        if let Some(mut piece) = cur.take() {
                            piece.push(bxp, byp, bp, btt);
                            pieces.push(piece);
                        }
                    } else if last_in && !cur_in {
                        let mut piece = Piece::new();
                        piece.push(bxp, byp, bp, btt);
                        cur = Some(piece);
                    }
                    last_in = cur_in;
                }
                last_t = t;
            }

            prev_in = last_in;
            if !prev_in {
                if let Some(piece) = cur.as_mut() {
                    piece.push(x1, y1, p1, t1);
                }
            } else {
                touched = true;
            }
        }

        if let Some(piece) = cur.take() {
            pieces.push(piece);
        }

        if !touched {
            return None;
        }

        let result = pieces
            .into_iter()
            .filter(|p| p.len() >= 2)
            .map(|p| s.copy_with_points(new_id(), p.xs, p.ys, p.ps, p.ts))
            .collect();
        Some(result)
    }
}

/// Sessão de apagamento reversível (para desfazer ou reverter palma), espelhando `EraseSession`.
#[derive(Debug)]
pub struct EraseSession {
    pub mode: EraserMode,
    pub radius: f32,
    pub started_at: u64,
    removed: HashMap<i64, Stroke>,
    added: HashMap<i64, Stroke>,
}

impl EraseSession {
    pub fn new(mode: EraserMode, radius: f32) -> Self {
        let started_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        Self {
            mode,
            radius,
            started_at,
            removed: HashMap::new(),
            added: HashMap::new(),
        }
    }

    pub fn erase<F>(
        &mut self,
        page: &mut PageModel,
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        mut on_removed: F,
    ) -> Option<RectBox>
    where
        F: FnMut(i64),
    {
        let candidates = page.query(RectBox::of_segment(ax, ay, bx, by, self.radius));
        let mut dirty: Option<RectBox> = None;

        for s in candidates {
            match self.mode {
                EraserMode::Stroke => {
                    if Eraser::hits(&s, ax, ay, bx, by, self.radius) {
                        page.remove(s.id);
                        self.track_removed(s.clone(), &mut on_removed);
                        dirty = Some(match dirty {
                            Some(b) => b.union(s.bounds),
                            None => s.bounds,
                        });
                    }
                }
                EraserMode::Precision => {
                    if let Some(parts) =
                        Eraser::split(&s, ax, ay, bx, by, self.radius, || page.new_id())
                    {
                        page.remove(s.id);
                        self.track_removed(s.clone(), &mut on_removed);
                        let mut area = s.bounds;
                        for p in parts {
                            area = area.union(p.bounds);
                            self.added.insert(p.id, p.clone());
                            let _ = page.add(p);
                        }
                        dirty = Some(match dirty {
                            Some(b) => b.union(area),
                            None => area,
                        });
                    }
                }
            }
        }
        dirty
    }

    fn track_removed<F>(&mut self, s: Stroke, on_removed: &mut F)
    where
        F: FnMut(i64),
    {
        on_removed(s.id);
        if self.added.remove(&s.id).is_none() {
            self.removed.insert(s.id, s);
        }
    }

    pub fn to_edit(&self) -> Edit {
        Edit::new(
            self.removed.values().cloned().collect(),
            self.added.values().cloned().collect(),
        )
    }

    pub fn revert(&mut self, page: &mut PageModel) -> Option<RectBox> {
        let e = self.to_edit();
        if e.is_empty() {
            return None;
        }
        page.apply(&e.inverse());
        self.removed.clear();
        self.added.clear();
        e.bounds()
    }
}
