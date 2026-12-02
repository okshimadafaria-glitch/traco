use std::collections::HashSet;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use lru::LruCache;
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, LineCap, LineJoin, Paint, PathBuilder, Pixmap,
    PixmapPaint, Rect, Stroke as SkiaStroke, StrokeDash, Transform,
};
use traco_core::diag::InputStats;
use traco_core::doc_state::{gid, DocState};
use traco_core::model::{PageImage, RectBox, Stroke, StrokeStyle};

use crate::paper_painter::PaperPainter;
use crate::stroke_painter::StrokePainter;
use crate::tile_engine::{TileEngine, TileKey};
use crate::{argb_to_color, argb_with_alpha};

const MAX_IMAGE_CACHE_BYTES: usize = 48 * 1024 * 1024; // 48 MiB

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub scale: f32,
    pub tx: f32,
    pub ty: f32,
    pub width: u32,
    pub height: u32,
}

impl Camera {
    pub fn visible_doc(self) -> RectBox {
        let s = self.scale.max(0.01);
        RectBox::new(
            -self.tx / s,
            -self.ty / s,
            (self.width as f32 - self.tx) / s,
            (self.height as f32 - self.ty) / s,
        )
    }

    pub fn page_transform(self, page_rect: RectBox) -> Transform {
        Transform::from_scale(self.scale, self.scale).post_translate(
            self.tx + page_rect.left * self.scale,
            self.ty + page_rect.top * self.scale,
        )
    }
}

#[derive(Debug, Clone)]
pub struct LaserTrail {
    pub xs: Vec<f32>,
    pub ys: Vec<f32>,
    pub color: u32,
    pub width_px: f32,
    pub glow: bool,
    pub alpha_factor: f32,
}

#[derive(Default)]
pub struct LiveOverlay {
    pub active_stroke: bool,
    pub active_page: usize,
    pub active_style: Option<StrokeStyle>,
    pub active_xs: Vec<f32>,
    pub active_ys: Vec<f32>,
    pub active_ps: Vec<f32>,
    pub pred_x: Vec<f32>,
    pub pred_y: Vec<f32>,
    pub event_uptime_ms: u64,

    pub shape_page: usize,
    pub shape_style: Option<StrokeStyle>,
    pub shape_polylines: Vec<Vec<f32>>,

    pub lasso_xs: Vec<f32>,
    pub lasso_ys: Vec<f32>,
    pub lasso_rectangular: bool,

    pub selection_active: bool,
    pub selection_page: usize,
    pub selection_box_screen: Option<RectBox>,
    pub selection_rotation_deg: f32,
    pub hidden_stroke_ids: HashSet<i64>,
    pub hidden_image_id: Option<i64>,
    pub preview_strokes: Vec<Stroke>,
    pub preview_image: Option<PageImage>,

    pub cursor_visible: bool,
    pub cursor_x: f32,
    pub cursor_y: f32,
    pub cursor_radius: f32,

    pub snap_pulse: Option<(f32, f32, f32)>, // (screen_x, screen_y, progress 0..1)
    pub laser_trails: Vec<LaserTrail>,
}

struct CachedImage {
    pixmap: Arc<Pixmap>,
    bytes: usize,
}

/// Motor de composição de cena em 4 estágios com cache incremental de tinta,
/// espelhando `render/SceneRenderer.kt`.
pub struct SceneRenderer {
    pub painter: StrokePainter,
    pub paper: PaperPainter,
    ink_pixmap: Option<Pixmap>,
    cache_valid: bool,
    cache_cam: Option<Camera>,
    cache_doc_version: u64,
    image_cache: LruCache<String, CachedImage>,
    image_cache_bytes: usize,
    notebook_dir: Option<PathBuf>,
    pub dark_ui: bool,
    pub paper_tone: i32,
    pub paper_grain: bool,
}

impl Default for SceneRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl SceneRenderer {
    pub fn new() -> Self {
        Self {
            painter: StrokePainter::new(),
            paper: PaperPainter::new(),
            ink_pixmap: None,
            cache_valid: false,
            cache_cam: None,
            cache_doc_version: 0,
            image_cache: LruCache::new(NonZeroUsize::new(128).unwrap_or(NonZeroUsize::MIN)),
            image_cache_bytes: 0,
            notebook_dir: None,
            dark_ui: true,
            paper_tone: 1,
            paper_grain: true,
        }
    }

    pub fn set_notebook_dir(&mut self, dir: Option<PathBuf>) {
        if self.notebook_dir != dir {
            self.notebook_dir = dir;
            self.image_cache.clear();
            self.image_cache_bytes = 0;
            self.invalidate_ink_cache();
        }
    }

    pub fn invalidate_ink_cache(&mut self) {
        self.cache_valid = false;
    }

    pub fn clear_all_caches(&mut self) {
        self.painter.clear_cache();
        self.image_cache.clear();
        self.image_cache_bytes = 0;
        self.cache_valid = false;
    }

    /// Consolida um único traço recém-escrito diretamente no cache `ink_pixmap` sem reconstruir a tela.
    pub fn append_committed_stroke(&mut self, doc: &DocState, page_idx: usize, stroke: &Stroke) {
        if !self.cache_valid {
            return;
        }
        let Some(cam) = self.cache_cam else {
            return;
        };
        let Some(pm) = self.ink_pixmap.as_mut() else {
            return;
        };
        let rect = doc.layout.rects[page_idx];
        let tr = cam.page_transform(rect);
        let mut pmut = pm.as_mut();
        self.painter
            .draw_committed(&mut pmut, tr, None, stroke, gid(page_idx, stroke.id));
        self.cache_doc_version = doc.version;
    }

    /// Redesenha o frame completo nos 4 estágios (Fundo/PDF → Imagens → Tinta consolidada → Overlay).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_frame(
        &mut self,
        target: &mut Pixmap,
        doc: &DocState,
        cam: Camera,
        navigating: bool,
        tiles: Option<&TileEngine>,
        overlay: &LiveOverlay,
        stats: Option<&InputStats>,
    ) {
        let t0 = Instant::now();
        let w = cam.width.max(1);
        let h = cam.height.max(1);
        if target.width() != w || target.height() != h {
            return;
        }

        // Fundo da mesa
        target.fill(argb_to_color(PaperPainter::desk_color(self.dark_ui)));

        let vis = cam.visible_doc();
        let page_range = doc.layout.pages_in(vis);

        // Estágio 1: Folhas de papel e páginas/tiles PDF
        if let Some(range) = page_range.clone() {
            self.draw_pages_and_pdf(target, doc, cam, navigating, tiles, range);
        }

        // Estágio 2: Imagens da página (abaixo da tinta)
        if let Some(range) = page_range.clone() {
            self.draw_page_images(target, doc, cam, range, overlay);
        }

        // Estágio 3: Tinta consolidada (com cache incremental)
        if let Some(range) = page_range.clone() {
            self.draw_committed_ink(target, doc, cam, navigating, range, overlay);
        }

        // Estágio 4: Camada ao vivo (traço ativo, formas, laço, gizmo, borracha, laser)
        self.draw_live_overlay(target, doc, cam, overlay, stats);

        if let Some(st) = stats {
            st.record_frame(t0.elapsed().as_nanos() as u64);
        }
    }

    fn draw_pages_and_pdf(
        &self,
        target: &mut Pixmap,
        doc: &DocState,
        cam: Camera,
        navigating: bool,
        tiles: Option<&TileEngine>,
        range: std::ops::RangeInclusive<usize>,
    ) {
        let mut missing_bases = Vec::new();
        let mut any_pdf = false;

        for p in range.clone() {
            let spec = doc.pages[p].spec;
            let rect = doc.layout.rects[p];
            let sx = cam.tx + rect.left * cam.scale;
            let sy = cam.ty + rect.top * cam.scale;
            let sw = rect.width() * cam.scale;
            let sh = rect.height() * cam.scale;

            if spec.is_pdf() {
                any_pdf = true;
                // Sombra
                if let Some(r) = Rect::from_xywh(sx + 2.0, sy + 4.0, sw, sh) {
                    let mut sp = Paint::default();
                    sp.set_color(argb_to_color(0x26000000));
                    target.fill_rect(r, &sp, Transform::identity(), None);
                }
                // Fundo branco da página PDF
                if let Some(r) = Rect::from_xywh(sx, sy, sw, sh) {
                    let mut wp = Paint::default();
                    wp.set_color(Color::WHITE);
                    target.fill_rect(r, &wp, Transform::identity(), None);
                }
                if let Some(eng) = tiles {
                    if let Some(base) = eng.get_page_base(p) {
                        let sc_x = sw / base.width() as f32;
                        let sc_y = sh / base.height() as f32;
                        target.draw_pixmap(
                            0,
                            0,
                            (*base).as_ref(),
                            &PixmapPaint {
                                quality: FilterQuality::Bilinear,
                                ..PixmapPaint::default()
                            },
                            Transform::from_scale(sc_x, sc_y).post_translate(sx, sy),
                            None,
                        );
                    } else {
                        missing_bases.push(p);
                    }
                }
                // Borda
                if let Some(r) = Rect::from_xywh(sx, sy, sw, sh) {
                    let mut bp = Paint::default();
                    bp.set_color(argb_to_color(0x22000000));
                    let path = PathBuilder::from_rect(r);
                    target.stroke_path(
                        &path,
                        &bp,
                        &SkiaStroke {
                            width: 1.0,
                            ..SkiaStroke::default()
                        },
                        Transform::identity(),
                        None,
                    );
                }
            } else {
                let mut pm = target.as_mut();
                self.paper.draw_screen(
                    &mut pm,
                    spec,
                    sx,
                    sy,
                    cam.scale,
                    self.paper_tone,
                    self.paper_grain,
                    true,
                );
            }
        }

        // Tiles PDF de alta resolução (somente quando realmente ampliado além da base 1600px!)
        if any_pdf {
            if let Some(eng) = tiles {
                if eng.has_pdf {
                    let mut missing_tiles = Vec::new();
                    let need_hi_tiles = cam.scale > 1.35;
                    if need_hi_tiles {
                        let level = TileEngine::level_for(cam.scale);
                        let ls = TileEngine::level_scale(level);
                        let tile_doc = TileEngine::SIZE as f32 / ls;
                        let vis = cam.visible_doc();
                        let tx0 = (vis.left / tile_doc).floor() as i32;
                        let tx1 = (vis.right / tile_doc).floor() as i32;
                        let ty0 = (vis.top / tile_doc).floor() as i32;
                        let ty1 = (vis.bottom / tile_doc).floor() as i32;
                        let cx = (tx0 + tx1) / 2;
                        let cy = (ty0 + ty1) / 2;

                        for ty in ty0..=ty1 {
                            for tx in tx0..=tx1 {
                                let key = TileKey { level, tx, ty };
                                let dr = TileEngine::doc_rect(key);
                                let hits_pdf = range.clone().any(|p| {
                                    doc.pages[p].spec.is_pdf() && doc.layout.rects[p].intersects(dr)
                                });
                                if !hits_pdf {
                                    continue;
                                }
                                if let Some(tile_pm) = eng.get_tile(key) {
                                    let dx = cam.tx + dr.left * cam.scale - 0.5;
                                    let dy = cam.ty + dr.top * cam.scale - 0.5;
                                    let sc = (dr.width() * cam.scale + 1.0) / TileEngine::SIZE as f32;
                                    target.draw_pixmap(
                                        0,
                                        0,
                                        (*tile_pm).as_ref(),
                                        &PixmapPaint {
                                            quality: FilterQuality::Bilinear,
                                            ..PixmapPaint::default()
                                        },
                                        Transform::from_scale(sc, sc).post_translate(dx, dy),
                                        None,
                                    );
                                } else if !navigating {
                                    missing_tiles.push(key);
                                }
                            }
                        }
                        missing_tiles.sort_by_key(|k| (k.tx - cx).abs() + (k.ty - cy).abs());
                    }

                    if !missing_bases.is_empty() || !missing_tiles.is_empty() {
                        eng.request(&missing_bases, &missing_tiles);
                    }
                }
            }
        }
    }

    fn load_page_image(&mut self, file_name: &str) -> Option<Arc<Pixmap>> {
        if let Some(hit) = self.image_cache.get(file_name) {
            return Some(Arc::clone(&hit.pixmap));
        }
        let dir = self.notebook_dir.as_ref()?;
        let path = dir.join("images").join(file_name);
        let pm = load_image_as_pixmap(&path)?;
        let bytes = (pm.width() * pm.height() * 4) as usize;
        let arc = Arc::new(pm);
        self.image_cache_bytes += bytes;
        if let Some(old) = self.image_cache.put(
            file_name.to_string(),
            CachedImage {
                pixmap: Arc::clone(&arc),
                bytes,
            },
        ) {
            self.image_cache_bytes = self.image_cache_bytes.saturating_sub(old.bytes);
        }
        while self.image_cache_bytes > MAX_IMAGE_CACHE_BYTES {
            if let Some((_, ev)) = self.image_cache.pop_lru() {
                self.image_cache_bytes = self.image_cache_bytes.saturating_sub(ev.bytes);
            } else {
                break;
            }
        }
        Some(arc)
    }

    fn draw_page_images(
        &mut self,
        target: &mut Pixmap,
        doc: &DocState,
        cam: Camera,
        range: std::ops::RangeInclusive<usize>,
        overlay: &LiveOverlay,
    ) {
        for p in range {
            let rect = doc.layout.rects[p];
            let page_tr = cam.page_transform(rect);
            let imgs = doc.pages[p].images.clone();
            for img in imgs {
                if overlay.selection_active
                    && overlay.selection_page == p
                    && overlay.hidden_image_id == Some(img.id)
                {
                    continue;
                }
                self.draw_single_image(target, page_tr, &img);
            }
            if overlay.selection_active && overlay.selection_page == p {
                if let Some(prev) = &overlay.preview_image {
                    self.draw_single_image(target, page_tr, prev);
                }
            }
        }
    }

    fn draw_single_image(&mut self, target: &mut Pixmap, page_tr: Transform, img: &PageImage) {
        let Some(pm) = self.load_page_image(&img.file_name) else {
            return;
        };
        let sx = img.width / pm.width().max(1) as f32;
        let sy = img.height / pm.height().max(1) as f32;
        let local = if img.rotation_deg.abs() > 0.01 {
            Transform::from_scale(sx, sy)
                .post_translate(-img.width * 0.5, -img.height * 0.5)
                .post_rotate(img.rotation_deg)
                .post_translate(img.center_x(), img.center_y())
        } else {
            Transform::from_scale(sx, sy).post_translate(img.x, img.y)
        };
        let tr = local.post_concat(page_tr);
        target.draw_pixmap(
            0,
            0,
            (*pm).as_ref(),
            &PixmapPaint {
                opacity: img.alpha.clamp(0.0, 1.0),
                quality: FilterQuality::Bilinear,
                ..PixmapPaint::default()
            },
            tr,
            None,
        );
    }

    fn draw_committed_ink(
        &mut self,
        target: &mut Pixmap,
        doc: &DocState,
        cam: Camera,
        navigating: bool,
        range: std::ops::RangeInclusive<usize>,
        overlay: &LiveOverlay,
    ) {
        let bypass_cache = navigating
            || (overlay.selection_active && !overlay.hidden_stroke_ids.is_empty());

        if !bypass_cache {
            let needs_rebuild = !self.cache_valid
                || self.cache_cam != Some(cam)
                || self.cache_doc_version != doc.version
                || self
                    .ink_pixmap
                    .as_ref()
                    .map(|p| p.width() != cam.width || p.height() != cam.height)
                    .unwrap_or(true);

            if needs_rebuild {
                let mut pm = self
                    .ink_pixmap
                    .take()
                    .filter(|p| p.width() == cam.width && p.height() == cam.height)
                    .unwrap_or_else(|| {
                        Pixmap::new(cam.width.max(1), cam.height.max(1)).expect("ink pixmap")
                    });
                pm.fill(Color::TRANSPARENT);
                self.draw_vectors_directly(&mut pm, doc, cam, range, None);
                self.ink_pixmap = Some(pm);
                self.cache_cam = Some(cam);
                self.cache_doc_version = doc.version;
                self.cache_valid = true;
            }

            if let Some(pm) = &self.ink_pixmap {
                target.draw_pixmap(
                    0,
                    0,
                    pm.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            }
            return;
        }

        // Durante navegação com muitos traços (> 900), usa proxy transformado do cache anterior
        let hidden = if overlay.selection_active && !overlay.hidden_stroke_ids.is_empty() {
            Some((overlay.selection_page, &overlay.hidden_stroke_ids))
        } else {
            None
        };

        if hidden.is_none() && self.cache_valid {
            let total_strokes: usize = range.clone().map(|p| doc.pages[p].snapshot.len()).sum();
            if total_strokes > 900 {
                if let (Some(prev), Some(pm)) = (self.cache_cam, &self.ink_pixmap) {
                    let ratio = cam.scale / prev.scale.max(0.01);
                    if (0.35..=3.0).contains(&ratio) {
                        let dx = cam.tx - prev.tx * ratio;
                        let dy = cam.ty - prev.ty * ratio;
                        target.draw_pixmap(
                            0,
                            0,
                            pm.as_ref(),
                            &PixmapPaint {
                                quality: FilterQuality::Bilinear,
                                ..PixmapPaint::default()
                            },
                            Transform::from_scale(ratio, ratio).post_translate(dx, dy),
                            None,
                        );
                        return;
                    }
                }
            }
        }

        self.draw_vectors_directly(target, doc, cam, range, hidden);
    }

    fn draw_vectors_directly(
        &mut self,
        dst: &mut Pixmap,
        doc: &DocState,
        cam: Camera,
        range: std::ops::RangeInclusive<usize>,
        hidden: Option<(usize, &HashSet<i64>)>,
    ) {
        let vis = cam.visible_doc();
        let mut pmut = dst.as_mut();
        for p in range {
            let rect = doc.layout.rects[p];
            let local_vis = vis.translate(-rect.left, -rect.top);
            let tr = cam.page_transform(rect);
            let skip_set = hidden.and_then(|(hp, set)| if hp == p { Some(set) } else { None });
            for s in &doc.pages[p].snapshot {
                if !s.bounds.intersects(local_vis) {
                    continue;
                }
                if let Some(set) = skip_set {
                    if set.contains(&s.id) {
                        continue;
                    }
                }
                self.painter
                    .draw_committed(&mut pmut, tr, None, s, gid(p, s.id));
            }
        }
    }

    fn draw_live_overlay(
        &mut self,
        target: &mut Pixmap,
        doc: &DocState,
        cam: Camera,
        ov: &LiveOverlay,
        stats: Option<&InputStats>,
    ) {
        // 1) Seleção ativa: prévia dos traços transformados + gizmo
        if ov.selection_active {
            if let Some(rect) = doc.layout.rects.get(ov.selection_page).copied() {
                let tr = cam.page_transform(rect);
                let mut pmut = target.as_mut();
                for s in &ov.preview_strokes {
                    self.painter.draw_live(
                        &mut pmut,
                        tr,
                        None,
                        &s.style,
                        &s.xs,
                        &s.ys,
                        &s.ps,
                        s.len(),
                        cam.scale,
                    );
                }
            }
            if let Some(sb) = ov.selection_box_screen {
                draw_selection_gizmo(target, sb, ov.selection_rotation_deg);
            }
        }

        // 2) Prévia de forma (arraste da galeria ou Desenhar e Segurar)
        if !ov.shape_polylines.is_empty() {
            if let (Some(style), Some(rect)) =
                (ov.shape_style.as_ref(), doc.layout.rects.get(ov.shape_page).copied())
            {
                let tr = cam.page_transform(rect);
                let mut pmut = target.as_mut();
                for poly in &ov.shape_polylines {
                    let n = poly.len() / 2;
                    if n < 2 {
                        continue;
                    }
                    let xs: Vec<f32> = (0..n).map(|i| poly[i * 2]).collect();
                    let ys: Vec<f32> = (0..n).map(|i| poly[i * 2 + 1]).collect();
                    let ps = vec![0.6_f32; n];
                    self.painter
                        .draw_live(&mut pmut, tr, None, style, &xs, &ys, &ps, n, cam.scale);
                }
            }
        } else if ov.active_stroke {
            // 3) Traço ativo + pontos previstos
            if let (Some(style), Some(rect)) = (
                ov.active_style.as_ref(),
                doc.layout.rects.get(ov.active_page).copied(),
            ) {
                let t_draw = Instant::now();
                let mut xs = ov.active_xs.clone();
                let mut ys = ov.active_ys.clone();
                let mut ps = ov.active_ps.clone();
                let last_p = ps.last().copied().unwrap_or(0.5);
                for (i, (&px, &py)) in ov.pred_x.iter().zip(ov.pred_y.iter()).enumerate() {
                    xs.push(px);
                    ys.push(py);
                    ps.push((last_p * (1.0 - 0.12 * (i + 1) as f32)).max(0.05));
                }
                let tr = cam.page_transform(rect);
                let mut pmut = target.as_mut();
                self.painter.draw_live(
                    &mut pmut,
                    tr,
                    None,
                    style,
                    &xs,
                    &ys,
                    &ps,
                    xs.len(),
                    cam.scale,
                );
                if let Some(st) = stats {
                    let draw_ns = t_draw.elapsed().as_nanos() as u64;
                    st.record_render(draw_ns as f32 / 1_000_000.0, draw_ns);
                }
            }
        }

        // 4) Laço em andamento
        if ov.lasso_xs.len() >= 2 {
            let mut pb = PathBuilder::new();
            if ov.lasso_rectangular {
                let x0 = ov.lasso_xs[0];
                let y0 = ov.lasso_ys[0];
                let x1 = *ov.lasso_xs.last().unwrap_or(&x0);
                let y1 = *ov.lasso_ys.last().unwrap_or(&y0);
                if let Some(r) = Rect::from_ltrb(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)) {
                    pb.push_rect(r);
                }
            } else {
                pb.move_to(ov.lasso_xs[0], ov.lasso_ys[0]);
                for i in 1..ov.lasso_xs.len() {
                    pb.line_to(ov.lasso_xs[i], ov.lasso_ys[i]);
                }
                pb.close();
            }
            if let Some(path) = pb.finish() {
                let mut fill = Paint {
                    anti_alias: true,
                    ..Paint::default()
                };
                fill.set_color(argb_to_color(0x105B7CFF));
                target.fill_path(&path, &fill, FillRule::Winding, Transform::identity(), None);

                let mut stroke_paint = Paint {
                    anti_alias: true,
                    ..Paint::default()
                };
                stroke_paint.set_color(argb_to_color(0xFF5B7CFF));
                let stroke = SkiaStroke {
                    width: 2.2,
                    dash: StrokeDash::new(vec![11.0, 8.0], 0.0),
                    ..SkiaStroke::default()
                };
                target.stroke_path(&path, &stroke_paint, &stroke, Transform::identity(), None);
            }
        }

        // 5) Cursor da borracha
        if ov.cursor_visible {
            let mut pb = PathBuilder::new();
            pb.push_circle(ov.cursor_x, ov.cursor_y, ov.cursor_radius.max(6.0));
            if let Some(path) = pb.finish() {
                let mut fill = Paint {
                    anti_alias: true,
                    ..Paint::default()
                };
                fill.set_color(argb_to_color(0x223B82F6));
                target.fill_path(&path, &fill, FillRule::Winding, Transform::identity(), None);
                let mut stroke = Paint {
                    anti_alias: true,
                    ..Paint::default()
                };
                stroke.set_color(argb_to_color(0xCC3B82F6));
                target.stroke_path(
                    &path,
                    &stroke,
                    &SkiaStroke {
                        width: 2.0,
                        ..SkiaStroke::default()
                    },
                    Transform::identity(),
                    None,
                );
            }
        }

        // 6) Pulso visual discreto de confirmação (substituto PC da vibração ao virar forma)
        if let Some((px, py, t)) = ov.snap_pulse {
            let r = 8.0 + 26.0 * t;
            let alpha = ((1.0 - t) * 210.0).clamp(0.0, 255.0) as u8;
            let mut pb = PathBuilder::new();
            pb.push_circle(px, py, r);
            if let Some(path) = pb.finish() {
                let mut sp = Paint {
                    anti_alias: true,
                    ..Paint::default()
                };
                sp.set_color(argb_with_alpha(0xFF5B7CFF, alpha));
                target.stroke_path(
                    &path,
                    &sp,
                    &SkiaStroke {
                        width: 2.4,
                        ..SkiaStroke::default()
                    },
                    Transform::identity(),
                    None,
                );
            }
        }

        // 7) Rastros de laser / marcador temporário
        for trail in &ov.laser_trails {
            draw_laser_trail(target, trail);
        }
    }
}

fn draw_selection_gizmo(target: &mut Pixmap, sb: RectBox, rot_deg: f32) {
    let cx = (sb.left + sb.right) * 0.5;
    let cy = (sb.top + sb.bottom) * 0.5;
    let tr = if rot_deg.abs() > 0.01 {
        Transform::from_translate(-cx, -cy)
            .post_rotate(rot_deg)
            .post_translate(cx, cy)
    } else {
        Transform::identity()
    };

    if let Some(r) = Rect::from_ltrb(sb.left, sb.top, sb.right, sb.bottom) {
        let box_path = PathBuilder::from_rect(r);
        let mut halo = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        halo.set_color(argb_to_color(0x66FFFFFF));
        target.stroke_path(
            &box_path,
            &halo,
            &SkiaStroke {
                width: 3.4,
                ..SkiaStroke::default()
            },
            tr,
            None,
        );

        let mut dash = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        dash.set_color(argb_to_color(0xFF5B7CFF));
        target.stroke_path(
            &box_path,
            &dash,
            &SkiaStroke {
                width: 1.8,
                dash: StrokeDash::new(vec![9.0, 6.0], 0.0),
                ..SkiaStroke::default()
            },
            tr,
            None,
        );
    }

    // Haste e alça de rotação no topo
    let mut stem = PathBuilder::new();
    stem.move_to(cx, sb.top);
    stem.line_to(cx, sb.top - 26.0);
    if let Some(p) = stem.finish() {
        let mut sp = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        sp.set_color(argb_to_color(0xFF5B7CFF));
        target.stroke_path(
            &p,
            &sp,
            &SkiaStroke {
                width: 1.8,
                ..SkiaStroke::default()
            },
            tr,
            None,
        );
    }
    draw_handle(target, cx, sb.top - 26.0, 6.5, tr);

    // 4 cantos
    for (hx, hy) in [
        (sb.left, sb.top),
        (sb.right, sb.top),
        (sb.right, sb.bottom),
        (sb.left, sb.bottom),
    ] {
        draw_handle(target, hx, hy, 6.5, tr);
    }

    // 4 bordas (se caixa > 90×90 px)
    if sb.width() > 90.0 && sb.height() > 90.0 {
        for (hx, hy) in [
            (cx, sb.top),
            (sb.right, cy),
            (cx, sb.bottom),
            (sb.left, cy),
        ] {
            draw_handle(target, hx, hy, 4.5, tr);
        }
    }
}

fn draw_handle(target: &mut Pixmap, x: f32, y: f32, r: f32, tr: Transform) {
    let mut pb = PathBuilder::new();
    pb.push_circle(x, y, r);
    if let Some(p) = pb.finish() {
        let mut fill = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        fill.set_color(Color::WHITE);
        target.fill_path(&p, &fill, FillRule::Winding, tr, None);
        let mut border = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        border.set_color(argb_to_color(0xFF5B7CFF));
        target.stroke_path(
            &p,
            &border,
            &SkiaStroke {
                width: 2.0,
                ..SkiaStroke::default()
            },
            tr,
            None,
        );
    }
}

fn draw_laser_trail(target: &mut Pixmap, trail: &LaserTrail) {
    let fade = trail.alpha_factor.clamp(0.0, 1.0);
    if fade <= 0.01 || trail.xs.len() < 2 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(trail.xs[0], trail.ys[0]);
    for i in 1..(trail.xs.len() - 1) {
        let mx = (trail.xs[i] + trail.xs[i + 1]) * 0.5;
        let my = (trail.ys[i] + trail.ys[i + 1]) * 0.5;
        pb.quad_to(trail.xs[i], trail.ys[i], mx, my);
    }
    let last = trail.xs.len() - 1;
    pb.line_to(trail.xs[last], trail.ys[last]);
    let Some(path) = pb.finish() else {
        return;
    };

    let w = trail.width_px.max(3.0);
    let make_stroke = |width: f32| SkiaStroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..SkiaStroke::default()
    };

    if !trail.glow {
        let mut p = Paint {
            anti_alias: true,
            blend_mode: BlendMode::SourceOver,
            ..Paint::default()
        };
        p.set_color(argb_with_alpha(trail.color, (200.0 * fade) as u8));
        target.stroke_path(&path, &p, &make_stroke(w), Transform::identity(), None);
    } else {
        // 3 camadas concêntricas de brilho GPU (idêntico ao SceneRenderer.kt)
        let passes = [
            (trail.color, (42.0 * fade) as u8, w * 2.4),
            (trail.color, (115.0 * fade) as u8, w * 1.35),
            (0xFFFFFFFF, (245.0 * fade) as u8, (w * 0.45).max(2.2)),
        ];
        for (col, alpha, width) in passes {
            let mut p = Paint {
                anti_alias: true,
                blend_mode: BlendMode::SourceOver,
                ..Paint::default()
            };
            p.set_color(argb_with_alpha(col, alpha));
            target.stroke_path(&path, &p, &make_stroke(width), Transform::identity(), None);
        }
    }
}

pub fn load_image_as_pixmap(path: &Path) -> Option<Pixmap> {
    let img = image::open(path).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let mut pm = Pixmap::new(w, h)?;
    let src = img.as_raw();
    let dst = pm.data_mut();
    for i in (0..dst.len()).step_by(4) {
        let a = src[i + 3] as f32 / 255.0;
        dst[i] = (src[i] as f32 * a).round() as u8;
        dst[i + 1] = (src[i + 1] as f32 * a).round() as u8;
        dst[i + 2] = (src[i + 2] as f32 * a).round() as u8;
        dst[i + 3] = src[i + 3];
    }
    Some(pm)
}
