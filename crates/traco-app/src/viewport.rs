use traco_core::model::RectBox;
use traco_render::scene_renderer::Camera;

/// Viewport de câmera com zoom centrado, clamp com margens de conforto e animação 210ms,
/// espelhando `ui/canvas/Viewport.kt`.
#[derive(Debug, Clone)]
pub struct Viewport {
    pub doc_w: f32,
    pub doc_h: f32,
    pub view_w: f32,
    pub view_h: f32,
    pub scale: f32,
    pub tx: f32,
    pub ty: f32,
    // Animação suave de zoom (210ms cubic ease-out)
    anim_active: bool,
    anim_start_s: f64,
    anim_from: (f32, f32, f32),
    anim_to: (f32, f32, f32),
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            doc_w: 2100.0,
            doc_h: 2970.0,
            view_w: 1200.0,
            view_h: 800.0,
            scale: 0.5,
            tx: 0.0,
            ty: 20.0,
            anim_active: false,
            anim_start_s: 0.0,
            anim_from: (0.5, 0.0, 20.0),
            anim_to: (0.5, 0.0, 20.0),
        }
    }
}

impl Viewport {
    pub fn fit_scale(&self) -> f32 {
        (self.view_w * 0.94 / self.doc_w.max(1.0)).max(0.05)
    }

    pub fn min_scale(&self) -> f32 {
        self.fit_scale() * 0.35
    }

    pub fn max_scale(&self) -> f32 {
        self.fit_scale() * 12.0
    }

    pub fn zoom_percent(&self) -> i32 {
        ((self.scale / self.fit_scale()) * 100.0)
            .round()
            .clamp(10.0, 1200.0) as i32
    }

    pub fn is_fitted_width(&self) -> bool {
        let f = self.fit_scale();
        (self.scale - f).abs() <= f * 0.025
    }

    pub fn set_doc_size(&mut self, w: f32, h: f32) {
        self.doc_w = w.max(100.0);
        self.doc_h = h.max(100.0);
        self.fit_width_at_top();
    }

    pub fn set_view_size(&mut self, w: f32, h: f32, preserve_zoom: bool) {
        let w = w.max(100.0);
        let h = h.max(100.0);
        if (w - self.view_w).abs() < 0.5 && (h - self.view_h).abs() < 0.5 {
            return;
        }
        if preserve_zoom && self.view_w > 1.0 && self.scale > 0.0 {
            let prev_ratio = self.scale / self.fit_scale();
            let center_doc_x = (self.view_w * 0.5 - self.tx) / self.scale;
            let top_doc_y = -self.ty / self.scale;
            self.view_w = w;
            self.view_h = h;
            self.scale = (self.fit_scale() * prev_ratio).clamp(self.min_scale(), self.max_scale());
            self.tx = w * 0.5 - center_doc_x * self.scale;
            self.ty = -top_doc_y * self.scale;
            self.clamp();
        } else {
            self.view_w = w;
            self.view_h = h;
            self.fit_width_at_top();
        }
    }

    pub fn fit_width_at_top(&mut self) {
        self.scale = self.fit_scale();
        self.tx = (self.view_w - self.doc_w * self.scale) * 0.5;
        self.ty = self.view_h * 0.04;
        self.clamp();
    }

    pub fn scroll_to_doc_y(&mut self, doc_y: f32) {
        self.ty = -doc_y * self.scale + 24.0;
        self.clamp();
    }

    pub fn to_doc(&self, sx: f32, sy: f32) -> (f32, f32) {
        ((sx - self.tx) / self.scale, (sy - self.ty) / self.scale)
    }

    pub fn to_screen(&self, dx: f32, dy: f32) -> (f32, f32) {
        (dx * self.scale + self.tx, dy * self.scale + self.ty)
    }

    pub fn camera(&self) -> Camera {
        Camera {
            scale: self.scale,
            tx: self.tx,
            ty: self.ty,
            width: self.view_w.round().max(1.0) as u32,
            height: self.view_h.round().max(1.0) as u32,
        }
    }

    pub fn visible_doc(&self) -> RectBox {
        self.camera().visible_doc()
    }

    pub fn pan_by(&mut self, dx: f32, dy: f32) -> bool {
        self.anim_active = false;
        let ox = self.tx;
        let oy = self.ty;
        self.tx += dx;
        self.ty += dy;
        self.clamp();
        (ox - self.tx).abs() > 0.01 || (oy - self.ty).abs() > 0.01
    }

    pub fn zoom_and_pan(
        &mut self,
        factor: f32,
        prev_fx: f32,
        prev_fy: f32,
        new_fx: f32,
        new_fy: f32,
    ) {
        self.anim_active = false;
        let doc_x = (prev_fx - self.tx) / self.scale;
        let doc_y = (prev_fy - self.ty) / self.scale;
        let ns = (self.scale * factor).clamp(self.min_scale(), self.max_scale());
        self.scale = ns;
        self.tx = new_fx - doc_x * ns;
        self.ty = new_fy - doc_y * ns;
        self.clamp();
    }

    pub fn start_zoom_anim(&mut self, target_scale: f32, focal_x: f32, focal_y: f32, now_s: f64) {
        let doc_x = (focal_x - self.tx) / self.scale;
        let doc_y = (focal_y - self.ty) / self.scale;
        let ns = target_scale.clamp(self.min_scale(), self.max_scale());
        let mut temp = self.clone();
        temp.scale = ns;
        temp.tx = focal_x - doc_x * ns;
        temp.ty = focal_y - doc_y * ns;
        temp.clamp();

        self.anim_active = true;
        self.anim_start_s = now_s;
        self.anim_from = (self.scale, self.tx, self.ty);
        self.anim_to = (temp.scale, temp.tx, temp.ty);
    }

    pub fn tick_anim(&mut self, now_s: f64) -> bool {
        if !self.anim_active {
            return false;
        }
        let t = ((now_s - self.anim_start_s) / 0.21).clamp(0.0, 1.0) as f32;
        let ease = 1.0 - (1.0 - t).powi(3);
        self.scale = self.anim_from.0 + (self.anim_to.0 - self.anim_from.0) * ease;
        self.tx = self.anim_from.1 + (self.anim_to.1 - self.anim_from.1) * ease;
        self.ty = self.anim_from.2 + (self.anim_to.2 - self.anim_from.2) * ease;
        if t >= 1.0 {
            self.anim_active = false;
            self.clamp();
        }
        true
    }

    pub fn clamp(&mut self) {
        let dw = self.doc_w * self.scale;
        let dh = self.doc_h * self.scale;

        if dw <= self.view_w * 0.90 {
            self.tx = (self.view_w - dw) * 0.5;
        } else if dw <= self.view_w * 0.96 {
            let slack = (self.view_w - dw) * 0.5;
            let lo = (slack * 0.5).min(self.view_w - dw - slack * 0.5);
            let hi = (slack * 0.5).max(self.view_w - dw - slack * 0.5);
            self.tx = self.tx.clamp(lo, hi);
        } else {
            let pad_x = self.view_w * 0.32;
            self.tx = self.tx.clamp(self.view_w - dw - pad_x, pad_x);
        }

        let top_pad = self.view_h * 0.08;
        let bottom_pad = self.view_h * 0.42;
        if dh + top_pad <= self.view_h {
            self.ty = ((self.view_h - dh) * 0.5).max(20.0);
        } else {
            self.ty = self.ty.clamp(self.view_h - dh - bottom_pad, top_pad);
        }
    }
}
