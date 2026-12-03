use std::f32::consts::PI;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, epaint::Vertex, Color32, ColorImage, Mesh, Pos2, Rect, Sense, Shape,
    Stroke as EguiStroke, TextureHandle, TextureOptions,
};
use tiny_skia::Pixmap;
use traco_core::diag::InputStats;
use traco_core::doc::{DocumentLayout, PageSpec};
use traco_core::doc_state::{gid, DocHistory, DocPage, DocState, PageEdit};
use traco_core::eraser::{EraseSession, Eraser};
use traco_core::geometry::{CurveSampler, SampleBuffer};
use traco_core::library::{now_ms, Notebook};
use traco_core::model::{
    PageImage, PageText, PenType, RectBox, RenderMode, Stroke, StrokeStyle, StrokeWidth,
};
use traco_core::page_model::Edit;
use traco_core::settings::{AppSettings, LaserMode, PenButtonAction};
use traco_core::shapes::{ShapeFactory, ShapeKind, ShapeRecognizer};
use traco_core::store::{IoExecutor, PageStore};
use traco_core::stroke_builder::StrokeBuilder;
use traco_render::pdf_source::PdfSource;
use traco_render::scene_renderer::{Camera, LiveOverlay, SceneRenderer};
use traco_render::tile_engine::TileEngine;

use crate::theme::{argb_opaque_egui, argb_to_egui};
use crate::viewport::Viewport;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolSelection {
    Pen(PenType),
    Eraser,
    Laser,
    Shape(ShapeKind),
    Select { rectangular: bool },
    Text,
    Image,
    Hand { move_mode: bool },
}

#[derive(Debug, Clone)]
pub struct EditingText {
    pub page: usize,
    pub existing_id: Option<i64>,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub font_size: f32,
    pub color: u32,
    pub buffer: String,
    pub just_opened: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InteractionMode {
    None,
    Pen,
    Erase,
    Pan,
    Laser,
    ShapeDrag,
    LassoDraw,
    SelectionTransform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HandleKind {
    None,
    Move,
    Rotate,
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
    Top,
    Right,
    Bottom,
    Left,
}

struct ActiveLaser {
    xs: Vec<f32>,
    ys: Vec<f32>,
    color: u32,
    width_px: f32,
    glow: bool,
    finished_at_s: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct SelectionAnchor {
    pub center_x: f32,
    pub top_y: f32,
    pub bottom_y: f32,
    pub is_image: bool,
    pub single_stroke: bool,
}

/// Controlador interativo do canvas otimizado para PC:
/// - Cena estática (papel, PDF, imagens, tinta consolidada) em textura GPU HiDPI (`bg_dirty`),
///   nunca re-renderizada enquanto o usuário escreve;
/// - Traço ao vivo, formas, laço, gizmo, borracha e laser desenhados diretamente na GPU
///   como malhas vetoriais Catmull-Rom (`egui::Mesh` / `wgpu`) a 60–240 Hz;
/// - Coleta todos os eventos `PointerMoved` sub-frame para máxima fidelidade de escrita.
pub struct CanvasController {
    pub viewport: Viewport,
    pub renderer: SceneRenderer,
    pub doc: Option<DocState>,
    pub history: DocHistory,
    pub tiles: Option<TileEngine>,
    pub notebook_dir: Option<PathBuf>,
    pub io: IoExecutor,
    pub stats: Arc<InputStats>,

    pub tool: ToolSelection,
    pub current_page: usize,
    pub toast: Option<(String, f64)>,

    // Clipboard compartilhado
    pub clip_strokes: Vec<Stroke>,
    pub clip_image: Option<PageImage>,

    // Estado de interação
    mode: InteractionMode,
    navigating: bool,
    nav_settle_at_s: Option<f64>,
    autosave_at_s: Option<f64>,
    prev_frame_s: f64,
    last_pointer_screen: Pos2,
    last_erase_doc: Option<(f32, f32)>,
    erase_page: usize,
    erase_session: Option<EraseSession>,

    // Traço ativo + Desenhar e Segurar (Shape Hold)
    builder: Option<StrokeBuilder>,
    active_page: usize,
    stroke_screen_len: f32,
    hold_pos: Pos2,
    hold_since_s: f64,
    shape_override: Option<Vec<Vec<f32>>>,
    snapped_line_start: Option<(f32, f32)>,
    snap_pulse_start: Option<(f32, f32, f64)>,

    // Buffers reutilizáveis para malha vetorial GPU ao vivo (zero alocação por quadro)
    live_widths: Vec<f32>,
    live_samples: SampleBuffer,
    // Traços recém-escritos mantidos na GPU durante escrita contínua (bake diferido 400ms)
    pending_gpu_strokes: Vec<(usize, Stroke)>,
    bake_pending_at_s: Option<f64>,

    // Arraste de forma da galeria
    shape_drag_page: usize,
    shape_start_page: (f32, f32),
    shape_end_page: (f32, f32),
    shape_preview_polys: Vec<Vec<f32>>,

    // Laser (múltiplos rastros com hold 950ms + fade 420ms)
    active_lasers: Vec<ActiveLaser>,

    // Laço e Seleção
    lasso_xs: Vec<f32>,
    lasso_ys: Vec<f32>,
    sel_page: usize,
    sel_strokes: Vec<Stroke>,
    sel_image: Option<PageImage>,
    sel_texts: Vec<PageText>,
    sel_orig_box: Option<RectBox>,
    sel_dx: f32,
    sel_dy: f32,
    sel_sx: f32,
    sel_sy: f32,
    sel_rot_deg: f32,
    sel_handle: HandleKind,
    sel_drag_start_doc: (f32, f32),
    sel_rot_start_ang: f32,

    // Ferramenta de Texto
    pub text_font_size: f32,
    pub text_color: u32,
    pub editing_text: Option<EditingText>,

    // Cache de fundo estático HiDPI (papel + PDF + imagens + tinta consolidada)
    frame_pixmap: Option<Pixmap>,
    frame_texture: Option<TextureHandle>,
    frame_dpi: f32,
    bg_dirty: bool,
    last_paper_tone: i32,
    last_paper_grain: bool,
    last_dark_ui: bool,
    last_tiles_rendered: u64,
}

impl CanvasController {
    pub fn new(io: IoExecutor, stats: Arc<InputStats>) -> Self {
        Self {
            viewport: Viewport::default(),
            renderer: SceneRenderer::new(),
            doc: None,
            history: DocHistory::default(),
            tiles: None,
            notebook_dir: None,
            io,
            stats,
            tool: ToolSelection::Pen(PenType::Fountain),
            current_page: 0,
            toast: None,
            clip_strokes: Vec::new(),
            clip_image: None,
            mode: InteractionMode::None,
            navigating: false,
            nav_settle_at_s: None,
            autosave_at_s: None,
            prev_frame_s: 0.0,
            last_pointer_screen: Pos2::ZERO,
            last_erase_doc: None,
            erase_page: 0,
            erase_session: None,
            builder: None,
            active_page: 0,
            stroke_screen_len: 0.0,
            hold_pos: Pos2::ZERO,
            hold_since_s: 0.0,
            shape_override: None,
            snapped_line_start: None,
            snap_pulse_start: None,
            live_widths: Vec::with_capacity(256),
            live_samples: SampleBuffer::with_capacity(512),
            pending_gpu_strokes: Vec::new(),
            bake_pending_at_s: None,
            shape_drag_page: 0,
            shape_start_page: (0.0, 0.0),
            shape_end_page: (0.0, 0.0),
            shape_preview_polys: Vec::new(),
            active_lasers: Vec::new(),
            lasso_xs: Vec::new(),
            lasso_ys: Vec::new(),
            sel_page: 0,
            sel_strokes: Vec::new(),
            sel_image: None,
            sel_texts: Vec::new(),
            sel_orig_box: None,
            sel_dx: 0.0,
            sel_dy: 0.0,
            sel_sx: 1.0,
            sel_sy: 1.0,
            sel_rot_deg: 0.0,
            sel_handle: HandleKind::None,
            sel_drag_start_doc: (0.0, 0.0),
            sel_rot_start_ang: 0.0,
            text_font_size: 34.0,
            text_color: 0xFF1F2329,
            editing_text: None,
            frame_pixmap: None,
            frame_texture: None,
            frame_dpi: 1.0,
            bg_dirty: true,
            last_paper_tone: -1,
            last_paper_grain: true,
            last_dark_ui: true,
            last_tiles_rendered: 0,
        }
    }

    pub fn open_notebook(
        &mut self,
        nb: &Notebook,
        dir: PathBuf,
        pdf_path: Option<PathBuf>,
        scroll_to_page: usize,
        ctx: &egui::Context,
    ) {
        self.save_now();
        self.pending_gpu_strokes.clear();
        self.bake_pending_at_s = None;
        self.clear_selection();
        self.history.clear();
        self.renderer.clear_all_caches();
        self.renderer.set_notebook_dir(Some(dir.clone()));
        self.notebook_dir = Some(dir.clone());

        let specs: Vec<PageSpec> = nb.pages.iter().map(|p| p.spec()).collect();
        let layout = DocumentLayout::new(specs, DocumentLayout::DEFAULT_GAP);
        let mut pages = Vec::with_capacity(nb.pages.len());

        for (i, meta) in nb.pages.iter().enumerate() {
            let mut dp = DocPage::new(i, meta.id.clone(), meta.spec());
            let store = PageStore::new(&dir, &meta.id, self.io.clone());
            if let Ok(content) = store.load_content() {
                dp.model
                    .load_all_with_texts(content.strokes, content.images, content.texts);
                dp.publish();
                dp.loaded = true;
            }
            dp.store = Some(store);
            pages.push(dp);
        }

        let pdf_src = pdf_path
            .as_ref()
            .and_then(|p| PdfSource::open(p).ok())
            .map(Arc::new);
        let ctx_clone = ctx.clone();
        let on_tile = Arc::new(move || ctx_clone.request_repaint());
        let tiles = TileEngine::new(
            layout.clone(),
            pdf_src,
            Some(Arc::clone(&self.stats)),
            Some(on_tile),
        );

        self.viewport.set_doc_size(layout.width, layout.height);
        let target_p = scroll_to_page.min(pages.len().saturating_sub(1));
        if let Some(r) = layout.rects.get(target_p) {
            self.viewport.scroll_to_doc_y(r.top);
        }
        self.current_page = target_p;
        self.doc = Some(DocState::new(layout, pages, pdf_path));
        self.tiles = Some(tiles);
        self.bg_dirty = true;
    }

    pub fn close_document(&mut self) {
        self.editing_text = None;
        self.save_now();
        self.pending_gpu_strokes.clear();
        self.bake_pending_at_s = None;
        self.clear_selection();
        self.doc = None;
        self.tiles = None;
        self.history.clear();
        self.renderer.clear_all_caches();
        self.bg_dirty = true;
    }

    pub fn save_now(&mut self) {
        self.autosave_at_s = None;
        if let Some(doc) = self.doc.as_mut() {
            for p in &mut doc.pages {
                if p.dirty {
                    if let Some(store) = &p.store {
                        store.save_snapshot_with_texts(
                            p.snapshot.clone(),
                            p.images.clone(),
                            p.texts.clone(),
                        );
                    }
                    p.dirty = false;
                }
            }
        }
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, now_s: f64) {
        self.toast = Some((msg.into(), now_s + 3.2));
    }

    pub fn has_selection(&self) -> bool {
        !self.sel_strokes.is_empty() || self.sel_image.is_some() || !self.sel_texts.is_empty()
    }

    pub fn has_clipboard(&self) -> bool {
        !self.clip_strokes.is_empty() || self.clip_image.is_some()
    }

    pub fn total_stroke_count(&self) -> usize {
        self.doc
            .as_ref()
            .map(|d| d.pages.iter().map(|p| p.model.stroke_count()).sum())
            .unwrap_or(0)
    }

    pub fn page_count(&self) -> usize {
        self.doc.as_ref().map(|d| d.pages.len()).unwrap_or(0)
    }

    pub fn scroll_to_page(&mut self, index: usize) {
        if let Some(doc) = &self.doc {
            if let Some(r) = doc.layout.rects.get(index) {
                self.viewport.scroll_to_doc_y(r.top);
                self.current_page = index;
                self.bg_dirty = true;
            }
        }
    }

    pub fn reset_zoom_to_fit(&mut self, now_s: f64) {
        let target = self.viewport.fit_scale();
        let fx = self.viewport.view_w * 0.5;
        let fy = self.viewport.view_h * 0.5;
        self.viewport.start_zoom_anim(target, fx, fy, now_s);
        self.bg_dirty = true;
    }

    pub fn zoom_by(&mut self, factor: f32) {
        let cx = self.viewport.view_w * 0.5;
        let cy = self.viewport.view_h * 0.5;
        self.viewport.zoom_and_pan(factor, cx, cy, cx, cy);
        self.bg_dirty = true;
    }

    pub fn clear_selection(&mut self) {
        let had = self.has_selection();
        self.sel_strokes.clear();
        self.sel_image = None;
        self.sel_texts.clear();
        self.sel_orig_box = None;
        self.sel_dx = 0.0;
        self.sel_dy = 0.0;
        self.sel_sx = 1.0;
        self.sel_sy = 1.0;
        self.sel_rot_deg = 0.0;
        self.sel_handle = HandleKind::None;
        if had {
            self.bg_dirty = true;
        }
    }

    pub fn selection_anchor(&self) -> Option<SelectionAnchor> {
        let sb = self.current_selection_box_screen()?;
        Some(SelectionAnchor {
            center_x: (sb.left + sb.right) * 0.5,
            top_y: sb.top,
            bottom_y: sb.bottom,
            is_image: self.sel_image.is_some()
                && self.sel_strokes.is_empty()
                && self.sel_texts.is_empty(),
            single_stroke: self.sel_strokes.len() == 1
                && self.sel_image.is_none()
                && self.sel_texts.is_empty(),
        })
    }

    pub fn undo(&mut self, now_s: f64) {
        self.clear_selection();
        let Some(ops) = self.history.undo() else {
            return;
        };
        self.apply_page_edits(ops, now_s);
    }

    pub fn redo(&mut self, now_s: f64) {
        self.clear_selection();
        let Some(ops) = self.history.redo() else {
            return;
        };
        self.apply_page_edits(ops, now_s);
    }

    fn apply_page_edits(&mut self, ops: Vec<PageEdit>, now_s: f64) {
        self.pending_gpu_strokes.clear();
        self.bake_pending_at_s = None;
        if let Some(doc) = self.doc.as_mut() {
            for pe in ops {
                if let Some(page) = doc.pages.get_mut(pe.page) {
                    for s in &pe.edit.removed {
                        doc.removed.insert(gid(pe.page, s.id));
                    }
                    page.model.apply(&pe.edit);
                    page.publish();
                    page.dirty = true;
                    if let Some(store) = &page.store {
                        store.record(pe.edit.clone());
                    }
                    doc.changed(pe.page, pe.edit.bounds());
                }
            }
        }
        self.renderer.invalidate_ink_cache();
        self.autosave_at_s = Some(now_s + 4.0);
        self.bg_dirty = true;
    }

    pub fn clear_current_page(&mut self, now_s: f64) {
        self.clear_selection();
        let p = self.current_page;
        let edit = if let Some(doc) = self.doc.as_mut() {
            if let Some(page) = doc.pages.get_mut(p) {
                let strokes = page.model.all();
                let imgs = page.model.all_images();
                let txts = page.model.all_texts();
                if strokes.is_empty() && imgs.is_empty() && txts.is_empty() {
                    return;
                }
                let e = Edit::with_all(strokes, vec![], imgs, vec![], txts, vec![]);
                page.model.apply(&e);
                page.publish();
                page.dirty = true;
                if let Some(store) = &page.store {
                    store.record(e.clone());
                }
                doc.changed(p, None);
                Some(e)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(e) = edit {
            self.history.push(vec![PageEdit::new(p, e)]);
            self.renderer.invalidate_ink_cache();
            self.autosave_at_s = Some(now_s + 4.0);
            self.bg_dirty = true;
        }
    }

    pub fn insert_image_from_path(&mut self, src_path: &Path, now_s: f64) -> Result<(), String> {
        let dir = self
            .notebook_dir
            .clone()
            .ok_or_else(|| "Nenhum caderno aberto".to_string())?;
        let img = image::open(src_path).map_err(|e| format!("Falha ao abrir imagem: {e}"))?;
        let max_dim = 2048u32;
        let resized = if img.width() > max_dim || img.height() > max_dim {
            img.resize(max_dim, max_dim, image::imageops::FilterType::Lanczos3)
        } else {
            img
        };
        let (iw, ih) = (resized.width().max(1) as f32, resized.height().max(1) as f32);

        let img_dir = dir.join("images");
        fs::create_dir_all(&img_dir).map_err(|e| e.to_string())?;
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let rand_suffix = (ts % 9000) + 1000;
        let file_name = format!("img_{ts}_{rand_suffix}.png");
        let dst = img_dir.join(&file_name);
        resized
            .save(&dst)
            .map_err(|e| format!("Falha ao salvar PNG: {e}"))?;

        let p = self.current_page;
        let vis = self.viewport.visible_doc();
        let added_img = if let Some(doc) = self.doc.as_mut() {
            let pr = doc.layout.rects[p];
            let max_w = pr.width() * 0.55;
            let max_h = pr.height() * 0.42;
            let s = (max_w / iw).min(max_h / ih).min(3.0);
            let w = (iw * s).max(120.0);
            let h = (ih * s).max(90.0);
            let cx = ((vis.left + vis.right) * 0.5 - pr.left)
                .clamp(w * 0.5, (pr.width() - w * 0.5).max(w * 0.5));
            let cy = ((vis.top + vis.bottom) * 0.5 - pr.top)
                .clamp(h * 0.5, (pr.height() - h * 0.5).max(h * 0.5));

            let page = &mut doc.pages[p];
            let pi = PageImage {
                id: page.model.new_id(),
                z: page.model.new_z(),
                file_name,
                x: cx - w * 0.5,
                y: cy - h * 0.5,
                width: w,
                height: h,
                rotation_deg: 0.0,
                alpha: 1.0,
                created_at: now_ms(),
            };
            let edit = Edit::with_images(vec![], vec![], vec![], vec![pi.clone()]);
            page.model.apply(&edit);
            page.publish();
            page.dirty = true;
            if let Some(store) = &page.store {
                store.record(edit.clone());
            }
            doc.changed(p, Some(pi.bounds()));
            self.history.push(vec![PageEdit::new(p, edit)]);
            Some(pi)
        } else {
            None
        };

        if let Some(pi) = added_img {
            self.select_image(p, pi);
            self.autosave_at_s = Some(now_s + 4.0);
            self.bg_dirty = true;
        }
        Ok(())
    }

    // ---- Operações de Seleção ----

    pub fn delete_selection(&mut self, now_s: f64) {
        if !self.has_selection() {
            return;
        }
        let p = self.sel_page;
        let edit = Edit::with_all(
            self.sel_strokes.clone(),
            vec![],
            self.sel_image.clone().into_iter().collect(),
            vec![],
            self.sel_texts.clone(),
            vec![],
        );
        self.clear_selection();
        self.history.push(vec![PageEdit::new(p, edit.clone())]);
        self.apply_page_edits(vec![PageEdit::new(p, edit)], now_s);
    }

    pub fn copy_selection(&mut self, now_s: f64) {
        if !self.has_selection() {
            return;
        }
        self.clip_strokes = self.sel_strokes.clone();
        self.clip_image = self.sel_image.clone();
        self.show_toast("Copiado", now_s);
    }

    pub fn cut_selection(&mut self, now_s: f64) {
        if !self.has_selection() {
            return;
        }
        self.copy_selection(now_s);
        self.delete_selection(now_s);
    }

    pub fn duplicate_selection(&mut self, now_s: f64) {
        if !self.has_selection() {
            return;
        }
        let p = self.sel_page;
        let (added_strokes, added_img) = if let Some(doc) = self.doc.as_mut() {
            let page = &mut doc.pages[p];
            let mut ns = Vec::new();
            for s in &self.sel_strokes {
                let id = page.model.new_id();
                let z = page.model.new_z();
                ns.push(s.transformed(id, Some(z), 45.0, 45.0, 1.0, 1.0, 0.0, 0.0, 0.0, None));
            }
            let ni = self.sel_image.as_ref().map(|img| {
                let mut c = img.clone();
                c.id = page.model.new_id();
                c.z = page.model.new_z();
                c.x += 45.0;
                c.y += 45.0;
                c
            });
            let edit = Edit::with_images(
                vec![],
                ns.clone(),
                vec![],
                ni.clone().into_iter().collect(),
            );
            page.model.apply(&edit);
            page.publish();
            page.dirty = true;
            if let Some(store) = &page.store {
                store.record(edit.clone());
            }
            doc.changed(p, edit.bounds());
            self.history.push(vec![PageEdit::new(p, edit)]);
            (ns, ni)
        } else {
            return;
        };

        self.renderer.invalidate_ink_cache();
        if let Some(img) = added_img {
            self.select_image(p, img);
        } else if !added_strokes.is_empty() {
            self.select_strokes(p, added_strokes);
        }
        self.autosave_at_s = Some(now_s + 4.0);
        self.bg_dirty = true;
    }

    pub fn paste_clipboard(&mut self, now_s: f64) {
        if !self.has_clipboard() {
            return;
        }
        let p = self.current_page;
        let vis = self.viewport.visible_doc();
        let (added_strokes, added_img) = if let Some(doc) = self.doc.as_mut() {
            let pr = doc.layout.rects[p];
            let target_cx = ((vis.left + vis.right) * 0.5 - pr.left)
                .clamp(100.0, (pr.width() - 100.0).max(100.0));
            let target_cy = ((vis.top + vis.bottom) * 0.5 - pr.top)
                .clamp(100.0, (pr.height() - 100.0).max(100.0));
            let page = &mut doc.pages[p];

            let mut ns = Vec::new();
            if !self.clip_strokes.is_empty() {
                let mut b = self.clip_strokes[0].bounds;
                for s in &self.clip_strokes[1..] {
                    b = b.union(s.bounds);
                }
                let dx = target_cx - (b.left + b.right) * 0.5 + 25.0;
                let dy = target_cy - (b.top + b.bottom) * 0.5 + 25.0;
                for s in &self.clip_strokes {
                    let id = page.model.new_id();
                    let z = page.model.new_z();
                    ns.push(s.transformed(id, Some(z), dx, dy, 1.0, 1.0, 0.0, 0.0, 0.0, None));
                }
            }
            let ni = self.clip_image.as_ref().map(|img| {
                let mut c = img.clone();
                c.id = page.model.new_id();
                c.z = page.model.new_z();
                c.x = target_cx - c.width * 0.5 + 25.0;
                c.y = target_cy - c.height * 0.5 + 25.0;
                c
            });

            let edit = Edit::with_images(
                vec![],
                ns.clone(),
                vec![],
                ni.clone().into_iter().collect(),
            );
            page.model.apply(&edit);
            page.publish();
            page.dirty = true;
            if let Some(store) = &page.store {
                store.record(edit.clone());
            }
            doc.changed(p, edit.bounds());
            self.history.push(vec![PageEdit::new(p, edit)]);
            (ns, ni)
        } else {
            return;
        };

        self.renderer.invalidate_ink_cache();
        if let Some(img) = added_img {
            self.select_image(p, img);
        } else if !added_strokes.is_empty() {
            self.select_strokes(p, added_strokes);
        }
        self.autosave_at_s = Some(now_s + 4.0);
        self.bg_dirty = true;
    }

    pub fn recolor_selection(&mut self, rgb_argb: u32, now_s: f64) {
        if self.sel_strokes.is_empty() && self.sel_texts.is_empty() {
            return;
        }
        let p = self.sel_page;
        let old_s = self.sel_strokes.clone();
        let old_t = self.sel_texts.clone();
        let (new_strokes, new_texts): (Vec<Stroke>, Vec<PageText>) =
            if let Some(doc) = self.doc.as_mut() {
                let page = &mut doc.pages[p];
                let ns = old_s
                    .iter()
                    .map(|s| {
                        let alpha = s.style.color & 0xFF00_0000;
                        let col = alpha | (rgb_argb & 0x00FF_FFFF);
                        let id = page.model.new_id();
                        s.transformed(id, Some(s.z), 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, Some(col))
                    })
                    .collect();
                let nt = old_t
                    .iter()
                    .map(|t| {
                        let mut c = t.clone();
                        c.color = 0xFF00_0000 | (rgb_argb & 0x00FF_FFFF);
                        c
                    })
                    .collect();
                (ns, nt)
            } else {
                return;
            };
        let edit = Edit::with_all(
            old_s,
            new_strokes.clone(),
            vec![],
            vec![],
            old_t,
            new_texts.clone(),
        );
        self.history.push(vec![PageEdit::new(p, edit.clone())]);
        self.apply_page_edits(vec![PageEdit::new(p, edit)], now_s);
        self.select_items(p, new_strokes, None, new_texts);
    }

    pub fn bring_selection_to_front(&mut self, now_s: f64) {
        self.reorder_selection(true, now_s);
    }

    pub fn send_selection_to_back(&mut self, now_s: f64) {
        self.reorder_selection(false, now_s);
    }

    fn reorder_selection(&mut self, front: bool, now_s: f64) {
        if !self.has_selection() {
            return;
        }
        let p = self.sel_page;
        let old_s = self.sel_strokes.clone();
        let old_i = self.sel_image.clone();
        let (new_s, new_i) = if let Some(doc) = self.doc.as_mut() {
            let page = &mut doc.pages[p];
            let mut z_cursor = if front {
                page.model.new_z()
            } else {
                page.model.min_z() - old_s.len() as i64
            };
            let ns: Vec<Stroke> = old_s
                .iter()
                .map(|s| {
                    let id = page.model.new_id();
                    let z = z_cursor;
                    z_cursor += 1;
                    s.transformed(id, Some(z), 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, None)
                })
                .collect();
            let ni = old_i.as_ref().map(|img| {
                let mut c = img.clone();
                c.z = if front { page.model.new_z() } else { page.model.min_z() };
                c
            });
            (ns, ni)
        } else {
            return;
        };
        let edit = Edit::with_images(
            old_s,
            new_s.clone(),
            old_i.into_iter().collect(),
            new_i.clone().into_iter().collect(),
        );
        self.history.push(vec![PageEdit::new(p, edit.clone())]);
        self.apply_page_edits(vec![PageEdit::new(p, edit)], now_s);
        if let Some(img) = new_i {
            self.select_image(p, img);
        } else {
            self.select_strokes(p, new_s);
        }
    }

    pub fn flip_selection_horizontal(&mut self, now_s: f64) {
        if self.sel_orig_box.is_none() {
            return;
        }
        self.sel_sx = -self.sel_sx;
        self.commit_selection_transform(now_s);
    }

    pub fn rotate_selection_90(&mut self, now_s: f64) {
        if !self.has_selection() {
            return;
        }
        self.sel_rot_deg += 90.0;
        self.commit_selection_transform(now_s);
    }

    pub fn snap_selection_to_shape(&mut self, now_s: f64) {
        if self.sel_strokes.len() != 1 || self.sel_image.is_some() {
            return;
        }
        let s = self.sel_strokes[0].clone();
        let Some(polys) = ShapeRecognizer::recognize(&s.xs, &s.ys, s.len()) else {
            self.show_toast("Traço mantido como original", now_s);
            return;
        };
        let p = self.sel_page;
        let added = self.build_strokes_from_polys(p, &polys, s.style);
        if added.is_empty() {
            return;
        }
        let edit = Edit::new(vec![s], added.clone());
        self.history.push(vec![PageEdit::new(p, edit.clone())]);
        self.apply_page_edits(vec![PageEdit::new(p, edit)], now_s);
        self.select_strokes(p, added);
    }

    fn select_strokes(&mut self, page: usize, strokes: Vec<Stroke>) {
        self.select_items(page, strokes, None, Vec::new());
    }

    fn select_image(&mut self, page: usize, img: PageImage) {
        self.select_items(page, Vec::new(), Some(img), Vec::new());
    }

    fn select_texts(&mut self, page: usize, texts: Vec<PageText>) {
        self.select_items(page, Vec::new(), None, texts);
    }

    fn select_items(
        &mut self,
        page: usize,
        strokes: Vec<Stroke>,
        image: Option<PageImage>,
        texts: Vec<PageText>,
    ) {
        let mut acc: Option<RectBox> = None;
        for s in &strokes {
            acc = Some(match acc {
                Some(b) => b.union(s.bounds),
                None => s.bounds,
            });
        }
        if let Some(img) = &image {
            let ib = img.bounds();
            acc = Some(match acc {
                Some(b) => b.union(ib),
                None => ib,
            });
        }
        for t in &texts {
            let tb = t.bounds();
            acc = Some(match acc {
                Some(b) => b.union(tb),
                None => tb,
            });
        }
        let Some(b) = acc else {
            self.clear_selection();
            return;
        };
        self.sel_page = page;
        self.sel_strokes = strokes;
        self.sel_image = image;
        self.sel_texts = texts;
        self.sel_orig_box = Some(b);
        self.sel_dx = 0.0;
        self.sel_dy = 0.0;
        self.sel_sx = 1.0;
        self.sel_sy = 1.0;
        self.sel_rot_deg = 0.0;
        self.bg_dirty = true;
    }

    fn current_selection_box_screen(&self) -> Option<RectBox> {
        let ob = self.sel_orig_box?;
        let doc = self.doc.as_ref()?;
        let pr = doc.layout.rects.get(self.sel_page)?;
        let cx = (ob.left + ob.right) * 0.5;
        let cy = (ob.top + ob.bottom) * 0.5;
        let hw = ob.width() * 0.5 * self.sel_sx.abs();
        let hh = ob.height() * 0.5 * self.sel_sy.abs();
        let (l, t) = self
            .viewport
            .to_screen(pr.left + cx - hw + self.sel_dx, pr.top + cy - hh + self.sel_dy);
        let (r, b) = self
            .viewport
            .to_screen(pr.left + cx + hw + self.sel_dx, pr.top + cy + hh + self.sel_dy);
        Some(RectBox::new(l, t, r, b))
    }

    fn preview_transformed_strokes(&self) -> Vec<Stroke> {
        let Some(ob) = self.sel_orig_box else {
            return Vec::new();
        };
        let cx = (ob.left + ob.right) * 0.5;
        let cy = (ob.top + ob.bottom) * 0.5;
        let rad = self.sel_rot_deg.to_radians();
        self.sel_strokes
            .iter()
            .map(|s| {
                s.transformed(
                    s.id,
                    Some(s.z),
                    self.sel_dx,
                    self.sel_dy,
                    self.sel_sx,
                    self.sel_sy,
                    cx,
                    cy,
                    rad,
                    None,
                )
            })
            .collect()
    }

    fn preview_transformed_image(&self) -> Option<PageImage> {
        let img = self.sel_image.as_ref()?;
        let mut c = img.clone();
        let cx = c.center_x() + self.sel_dx;
        let cy = c.center_y() + self.sel_dy;
        c.width = (c.width * self.sel_sx.abs()).max(20.0);
        c.height = (c.height * self.sel_sy.abs()).max(20.0);
        c.x = cx - c.width * 0.5;
        c.y = cy - c.height * 0.5;
        c.rotation_deg = (c.rotation_deg + self.sel_rot_deg) % 360.0;
        Some(c)
    }

    fn commit_selection_transform(&mut self, now_s: f64) {
        if !self.has_selection() {
            return;
        }
        let changed = self.sel_dx.abs() > 0.01
            || self.sel_dy.abs() > 0.01
            || (self.sel_sx - 1.0).abs() > 0.005
            || (self.sel_sy - 1.0).abs() > 0.005
            || self.sel_rot_deg.abs() > 0.05;
        if !changed {
            return;
        }
        let p = self.sel_page;
        let old_s = self.sel_strokes.clone();
        let old_i = self.sel_image.clone();
        let old_t = self.sel_texts.clone();
        let preview_s = self.preview_transformed_strokes();
        let preview_i = self.preview_transformed_image();
        let preview_t: Vec<PageText> = old_t
            .iter()
            .map(|t| {
                let mut c = t.translate(self.sel_dx, self.sel_dy);
                let scale_avg = (self.sel_sx.abs() + self.sel_sy.abs()) * 0.5;
                if (scale_avg - 1.0).abs() > 0.01 {
                    c.font_size = (c.font_size * scale_avg).clamp(12.0, 180.0);
                    c.width = (c.width * self.sel_sx.abs()).max(80.0);
                }
                c
            })
            .collect();

        let (new_s, new_i, new_t) = if let Some(doc) = self.doc.as_mut() {
            let page = &mut doc.pages[p];
            let ns: Vec<Stroke> = preview_s
                .into_iter()
                .map(|mut s| {
                    s.id = page.model.new_id();
                    s
                })
                .collect();
            (ns, preview_i, preview_t)
        } else {
            return;
        };

        let edit = Edit::with_all(
            old_s,
            new_s.clone(),
            old_i.into_iter().collect(),
            new_i.clone().into_iter().collect(),
            old_t,
            new_t.clone(),
        );
        self.history.push(vec![PageEdit::new(p, edit.clone())]);
        self.apply_page_edits(vec![PageEdit::new(p, edit)], now_s);
        self.select_items(p, new_s, new_i, new_t);
    }

    pub fn commit_editing_text(&mut self, now_s: f64) {
        let Some(ed) = self.editing_text.take() else {
            return;
        };
        let trimmed = ed.buffer.trim_end().to_string();
        let p = ed.page;
        let edit = if let Some(doc) = self.doc.as_mut() {
            let Some(page) = doc.pages.get_mut(p) else {
                return;
            };
            let existing = ed
                .existing_id
                .and_then(|id| page.model.all_texts().into_iter().find(|t| t.id == id));
            if trimmed.is_empty() {
                if let Some(old) = existing {
                    Some(Edit::with_texts(vec![old], vec![]))
                } else {
                    None
                }
            } else {
                let (id, z, created_at) = if let Some(ref old) = existing {
                    (old.id, old.z, old.created_at)
                } else {
                    (page.model.new_id(), page.model.new_z(), now_ms())
                };
                let new_txt = PageText {
                    id,
                    z,
                    text: trimmed,
                    x: ed.x,
                    y: ed.y,
                    width: ed.width,
                    font_size: ed.font_size,
                    color: ed.color,
                    created_at,
                };
                let removed = existing.into_iter().collect();
                Some(Edit::with_texts(removed, vec![new_txt]))
            }
        } else {
            None
        };
        if let Some(e) = edit {
            self.history.push(vec![PageEdit::new(p, e.clone())]);
            self.apply_page_edits(vec![PageEdit::new(p, e)], now_s);
        }
    }

    fn begin_text_at(&mut self, local: Pos2, now_s: f64) {
        self.commit_editing_text(now_s);
        self.clear_selection();
        let (dx, dy) = self.viewport.to_doc(local.x, local.y);
        let Some(doc) = &self.doc else { return };
        let Some(p) = doc.layout.page_at(dx, dy) else {
            return;
        };
        let pr = doc.layout.rects[p];
        let px = dx - pr.left;
        let py = dy - pr.top;
        let hit_margin = 14.0 / self.viewport.scale.max(0.1);
        if let Some(existing) = doc.pages[p].model.top_text_at(px, py, hit_margin) {
            self.text_font_size = existing.font_size;
            self.text_color = existing.color;
            self.editing_text = Some(EditingText {
                page: p,
                existing_id: Some(existing.id),
                x: existing.x,
                y: existing.y,
                width: existing.width,
                font_size: existing.font_size,
                color: existing.color,
                buffer: existing.text,
                just_opened: true,
            });
        } else {
            self.editing_text = Some(EditingText {
                page: p,
                existing_id: None,
                x: px,
                y: py,
                width: 480.0,
                font_size: self.text_font_size,
                color: self.text_color,
                buffer: String::new(),
                just_opened: true,
            });
        }
    }

    fn begin_hand_move(&mut self, local: Pos2) {
        let (dx, dy) = self.viewport.to_doc(local.x, local.y);
        let hit = if let Some(doc) = &self.doc {
            if let Some(p) = doc.layout.page_at(dx, dy) {
                let pr = doc.layout.rects[p];
                let px = dx - pr.left;
                let py = dy - pr.top;
                let margin = 18.0 / self.viewport.scale.max(0.1);
                if let Some(txt) = doc.pages[p].model.top_text_at(px, py, margin) {
                    Some((p, Vec::new(), None, vec![txt]))
                } else if let Some(img) = doc.pages[p].model.top_image_at(px, py, margin) {
                    Some((p, Vec::new(), Some(img), Vec::new()))
                } else {
                    let r = 24.0 / self.viewport.scale.max(0.1);
                    let hits = doc.pages[p]
                        .model
                        .query(RectBox::of_segment(px, py, px, py, r));
                    hits.into_iter()
                        .rev()
                        .find(|s| Eraser::hits(s, px, py, px, py, r))
                        .map(|s| (p, vec![s], None, Vec::new()))
                }
            } else {
                None
            }
        } else {
            None
        };

        if let Some((p, strokes, img, texts)) = hit {
            self.select_items(p, strokes, img, texts);
            self.mode = InteractionMode::SelectionTransform;
            self.sel_handle = HandleKind::Move;
            self.sel_drag_start_doc = (dx, dy);
        } else {
            // Arraste no vazio em modo Mover faz seleção retangular
            self.begin_lasso(local);
        }
    }

    fn build_strokes_from_polys(
        &mut self,
        page_idx: usize,
        polys: &[Vec<f32>],
        style: StrokeStyle,
    ) -> Vec<Stroke> {
        let Some(doc) = self.doc.as_mut() else {
            return Vec::new();
        };
        let page = &mut doc.pages[page_idx];
        let now = now_ms();
        let mut out = Vec::new();
        for poly in polys {
            let n = poly.len() / 2;
            if n < 2 {
                continue;
            }
            let xs: Vec<f32> = (0..n).map(|i| poly[i * 2]).collect();
            let ys: Vec<f32> = (0..n).map(|i| poly[i * 2 + 1]).collect();
            let ps = vec![0.6_f32; n];
            let ts: Vec<i32> = (0..n).map(|i| (i * 4) as i32).collect();
            let id = page.model.new_id();
            let z = page.model.new_z();
            out.push(Stroke::new(id, z, style, xs, ys, ps, ts, now));
        }
        out
    }

    fn active_pen_style(&self, pen: PenType, settings: &AppSettings) -> StrokeStyle {
        let cal = settings.pen_cal(pen);
        StrokeStyle {
            pen,
            color: cal.color,
            width: cal.width,
            pressure_gamma: settings.gamma_for_pen(pen),
            dash: cal.dash,
            tip_sharpness: cal.sharpness,
            tip_flatness: cal.flatness,
        }
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        settings: &AppSettings,
        dark_ui: bool,
        paper_tone: i32,
        on_toggle_eraser: &mut bool,
    ) -> Rect {
        let now_s = ui.input(|i| i.time);
        let avail = ui.available_size();
        let (rect, response) = ui.allocate_exact_size(avail, Sense::click_and_drag());

        let prev_w = self.viewport.view_w;
        let prev_h = self.viewport.view_h;
        self.viewport
            .set_view_size(rect.width(), rect.height(), true);
        if (prev_w - self.viewport.view_w).abs() > 0.5 || (prev_h - self.viewport.view_h).abs() > 0.5
        {
            self.bg_dirty = true;
        }

        if self.last_dark_ui != dark_ui
            || self.last_paper_tone != paper_tone
            || self.last_paper_grain != settings.paper_grain
        {
            self.last_dark_ui = dark_ui;
            self.last_paper_tone = paper_tone;
            self.last_paper_grain = settings.paper_grain;
            self.renderer.dark_ui = dark_ui;
            self.renderer.paper_tone = paper_tone;
            self.renderer.paper_grain = settings.paper_grain;
            self.bg_dirty = true;
        }

        // Verifica se novos tiles PDF ficaram prontos em background (nunca interrompe escrita ativa!)
        if self.mode == InteractionMode::None && self.pending_gpu_strokes.is_empty() {
            let (_, readout) = self.stats.snapshot();
            if readout.tiles_rendered != self.last_tiles_rendered {
                self.last_tiles_rendered = readout.tiles_rendered;
                self.bg_dirty = true;
            }
        }

        // Bake diferido dos traços recém-escritos na GPU após pausa de 400ms (zero travamento entre letras!)
        if let Some(t) = self.bake_pending_at_s {
            if self.mode == InteractionMode::None && now_s >= t {
                self.bake_pending_strokes_now();
            } else if self.mode == InteractionMode::None {
                ui.ctx().request_repaint();
            }
        }

        // Mantém taxa máxima do monitor (60–240 Hz) durante interação ativa
        if self.mode != InteractionMode::None {
            ui.ctx().request_repaint();
        }

        // Tick de animações e timers
        if self.viewport.tick_anim(now_s) {
            self.bg_dirty = true;
            ui.ctx().request_repaint();
        }
        if let Some(t) = self.nav_settle_at_s {
            if now_s >= t {
                self.navigating = false;
                self.nav_settle_at_s = None;
                self.bg_dirty = true;
            } else {
                ui.ctx().request_repaint();
            }
        }
        if let Some(t) = self.autosave_at_s {
            if now_s >= t {
                self.save_now();
            }
        }
        if let Some((_, exp)) = &self.toast {
            if now_s >= *exp {
                self.toast = None;
            }
        }

        if !self.active_lasers.is_empty() {
            self.active_lasers.retain(|l| match l.finished_at_s {
                None => true,
                Some(fin) => (now_s - fin) < (0.95 + 0.42),
            });
            ui.ctx().request_repaint();
        }

        if let Some((_, _, start)) = self.snap_pulse_start {
            if now_s - start >= 0.22 {
                self.snap_pulse_start = None;
            }
            ui.ctx().request_repaint();
        }

        // Desenhar e Segurar (Shape Hold)
        if self.mode == InteractionMode::Pen
            && settings.shape_hold
            && self.shape_override.is_none()
        {
            if let Some(b) = &self.builder {
                let hold_s = settings.shape_hold_ms as f64 / 1000.0;
                if self.stroke_screen_len >= 38.0 && b.count() >= 8 {
                    if now_s - self.hold_since_s >= hold_s {
                        if let Some(res) = ShapeRecognizer::recognize(&b.xs, &b.ys, b.count()) {
                            let n = b.count();
                            let end_dist = (b.xs[n - 1] - b.xs[0]).hypot(b.ys[n - 1] - b.ys[0]);
                            let mut len = 0.0_f32;
                            for i in 1..n {
                                len += (b.xs[i] - b.xs[i - 1]).hypot(b.ys[i] - b.ys[i - 1]);
                            }
                            if len > 1.0 && end_dist / len > 0.88 {
                                self.snapped_line_start = Some((b.xs[0], b.ys[0]));
                            }
                            self.shape_override = Some(res);
                            self.snap_pulse_start = Some((self.hold_pos.x, self.hold_pos.y, now_s));
                        }
                    } else {
                        ui.ctx().request_repaint();
                    }
                }
            }
        }

        // Entrada (com captura de todos os eventos PointerMoved sub-frame!)
        self.handle_input(ui, rect, &response, settings, now_s, on_toggle_eraser);
        self.prev_frame_s = now_s;

        if let Some(doc) = &self.doc {
            let (_, mid_y) = self
                .viewport
                .to_doc(self.viewport.view_w * 0.5, self.viewport.view_h * 0.4);
            if let Some(p) = doc.layout.nearest_page(mid_y) {
                self.current_page = p;
            }
        }

        // 1) Atualiza e desenha textura estática GPU SOMENTE se bg_dirty == true
        self.render_static_background_to_egui(ui, rect);

        // 2) Desenha camada ao vivo (traço ativo, formas, textos, laço, gizmo, borracha, laser)
        //    DIRETAMENTE NA GPU via egui::Painter / Mesh — ZERO latência, 60–240 Hz!
        self.draw_live_gpu_overlay(ui, rect, settings, now_s);

        // 3) Editor inline de texto sobre o canvas quando ativo
        self.draw_inline_text_editor(ui.ctx(), rect, now_s);

        rect
    }

    fn handle_input(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        response: &egui::Response,
        settings: &AppSettings,
        now_s: f64,
        on_toggle_eraser: &mut bool,
    ) {
        let space_held = ui.input(|i| i.key_down(egui::Key::Space));
        let ctrl_held = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);

        if response.hovered() {
            let (scroll_delta, zoom_delta, hover_pos) = ui.input(|i| {
                (
                    i.raw_scroll_delta,
                    i.zoom_delta(),
                    i.pointer.hover_pos(),
                )
            });
            if let Some(hp) = hover_pos {
                let lx = hp.x - rect.left();
                let ly = hp.y - rect.top();
                if (zoom_delta - 1.0).abs() > 0.001 {
                    self.viewport.zoom_and_pan(zoom_delta, lx, ly, lx, ly);
                    self.mark_navigating(now_s);
                } else if ctrl_held && scroll_delta.y.abs() > 0.1 {
                    let factor = if scroll_delta.y > 0.0 { 1.12 } else { 1.0 / 1.12 };
                    self.viewport.zoom_and_pan(factor, lx, ly, lx, ly);
                    self.mark_navigating(now_s);
                } else if scroll_delta.x.abs() > 0.1 || scroll_delta.y.abs() > 0.1 {
                    self.viewport.pan_by(scroll_delta.x * 1.2, scroll_delta.y * 1.2);
                    self.mark_navigating(now_s);
                }
            }
        }

        if !ui.ctx().wants_keyboard_input() {
            ui.input(|i| {
                if i.key_pressed(egui::Key::PageDown) {
                    self.viewport.pan_by(0.0, -self.viewport.view_h * 0.85);
                    self.mark_navigating(now_s);
                }
                if i.key_pressed(egui::Key::PageUp) {
                    self.viewport.pan_by(0.0, self.viewport.view_h * 0.85);
                    self.mark_navigating(now_s);
                }
                if ctrl_held && i.key_pressed(egui::Key::Num0) {
                    self.reset_zoom_to_fit(now_s);
                }
                if ctrl_held && i.key_pressed(egui::Key::Z) {
                    if i.modifiers.shift {
                        self.redo(now_s);
                    } else {
                        self.undo(now_s);
                    }
                }
                if ctrl_held && i.key_pressed(egui::Key::Y) {
                    self.redo(now_s);
                }
                if ctrl_held && i.key_pressed(egui::Key::C) {
                    self.copy_selection(now_s);
                }
                if ctrl_held && i.key_pressed(egui::Key::X) {
                    self.cut_selection(now_s);
                }
                if ctrl_held && i.key_pressed(egui::Key::V) {
                    self.paste_clipboard(now_s);
                }
                if ctrl_held && i.key_pressed(egui::Key::D) {
                    self.duplicate_selection(now_s);
                }
                if i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace) {
                    self.delete_selection(now_s);
                }
                if i.key_pressed(egui::Key::Escape) && self.has_selection() {
                    self.clear_selection();
                }
            });
        }

        let middle_down = ui.input(|i| i.pointer.button_down(egui::PointerButton::Middle));
        let secondary_pressed = ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary));
        let secondary_down = ui.input(|i| i.pointer.button_down(egui::PointerButton::Secondary));
        let primary_pressed = ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary));
        let primary_down = ui.input(|i| i.pointer.button_down(egui::PointerButton::Primary));
        let primary_released = ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary));
        let pointer_pos = ui.input(|i| i.pointer.interact_pos());

        // Coleta TODOS os eventos PointerMoved que chegaram durante este quadro
        let moved_points: Vec<Pos2> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|ev| match ev {
                    egui::Event::PointerMoved(p) => Some(Pos2::new(p.x - rect.left(), p.y - rect.top())),
                    _ => None,
                })
                .collect()
        });

        if secondary_pressed && response.hovered() && settings.pen_button == PenButtonAction::ToggleEraser {
            *on_toggle_eraser = true;
            return;
        }

        let Some(abs_pos) = pointer_pos else {
            if self.mode != InteractionMode::None && !primary_down && !middle_down {
                self.finish_interaction(settings, now_s);
            }
            return;
        };
        let local = Pos2::new(abs_pos.x - rect.left(), abs_pos.y - rect.top());
        // Usa response.hovered() para NUNCA roubar cliques de popovers, callout do laço ou menus por cima do canvas!
        let can_start_on_canvas = response.hovered() && rect.contains(abs_pos);

        if (primary_pressed || middle_down) && self.mode == InteractionMode::None && can_start_on_canvas {
            self.last_pointer_screen = local;
            if middle_down || space_held {
                self.mode = InteractionMode::Pan;
                return;
            }

            if self.has_selection() {
                let h = self.hit_test_selection_handle(local);
                if h != HandleKind::None {
                    self.mode = InteractionMode::SelectionTransform;
                    self.sel_handle = h;
                    self.sel_drag_start_doc = self.viewport.to_doc(local.x, local.y);
                    if let Some(sb) = self.current_selection_box_screen() {
                        let cx = (sb.left + sb.right) * 0.5;
                        let cy = (sb.top + sb.bottom) * 0.5;
                        self.sel_rot_start_ang =
                            (local.y - cy).atan2(local.x - cx).to_degrees() - self.sel_rot_deg;
                    }
                    return;
                } else {
                    self.clear_selection();
                    if matches!(self.tool, ToolSelection::Shape(_)) {
                        return;
                    }
                }
            }

            let erase_held = secondary_down && settings.pen_button == PenButtonAction::EraseWhileHeld;

            if erase_held || matches!(self.tool, ToolSelection::Eraser) {
                self.commit_editing_text(now_s);
                self.begin_erase(local, settings);
            } else {
                match self.tool {
                    ToolSelection::Pen(pen) => {
                        self.commit_editing_text(now_s);
                        self.begin_stroke(local, pen, settings, now_s);
                    }
                    ToolSelection::Laser => {
                        self.commit_editing_text(now_s);
                        self.begin_laser(local, settings);
                    }
                    ToolSelection::Shape(_) => {
                        self.commit_editing_text(now_s);
                        self.begin_shape_drag(local);
                    }
                    ToolSelection::Select { .. } => {
                        self.commit_editing_text(now_s);
                        self.begin_lasso(local);
                    }
                    ToolSelection::Text => {
                        self.begin_text_at(local, now_s);
                        return;
                    }
                    ToolSelection::Hand { move_mode: false } => {
                        self.commit_editing_text(now_s);
                        self.mode = InteractionMode::Pan;
                        return;
                    }
                    ToolSelection::Hand { move_mode: true } => {
                        self.commit_editing_text(now_s);
                        self.begin_hand_move(local);
                    }
                    ToolSelection::Eraser | ToolSelection::Image => {}
                }
            }
            if moved_points.is_empty() {
                return;
            }
        }

        if self.mode != InteractionMode::None && (primary_down || middle_down) {
            let pts: Vec<Pos2> = if !moved_points.is_empty() {
                moved_points
            } else if (local - self.last_pointer_screen).length() > 0.1 {
                vec![local]
            } else {
                Vec::new()
            };

            if !pts.is_empty() {
                self.stats
                    .record_samples(pts.len() as u32, (now_s * 1000.0) as u64);
                self.stats.set_pointer_state("Mouse/Pen", 0.55, 0.0, 1);

                let dt_frame = (now_s - self.prev_frame_s).clamp(0.001, 0.05);
                let count = pts.len();
                for (idx, pt) in pts.into_iter().enumerate() {
                    let frac = (idx + 1) as f64 / count as f64;
                    let sample_s = self.prev_frame_s + dt_frame * frac;
                    let delta = pt - self.last_pointer_screen;
                    match self.mode {
                        InteractionMode::Pan => {
                            self.viewport.pan_by(delta.x, delta.y);
                            self.mark_navigating(now_s);
                        }
                        InteractionMode::Pen => self.move_stroke(pt, sample_s),
                        InteractionMode::Erase => self.move_erase(pt, now_s),
                        InteractionMode::Laser => self.move_laser(pt),
                        InteractionMode::ShapeDrag => self.move_shape_drag(pt),
                        InteractionMode::LassoDraw => self.move_lasso(pt),
                        InteractionMode::SelectionTransform => self.move_selection_transform(pt),
                        InteractionMode::None => {}
                    }
                    self.last_pointer_screen = pt;
                }
            }
        }

        if primary_released || (self.mode == InteractionMode::Pan && !middle_down && !primary_down) {
            if self.mode != InteractionMode::None {
                self.finish_interaction(settings, now_s);
            }
        }
    }

    fn mark_navigating(&mut self, now_s: f64) {
        if !self.pending_gpu_strokes.is_empty() {
            self.pending_gpu_strokes.clear();
            self.bake_pending_at_s = None;
            self.renderer.invalidate_ink_cache();
        }
        self.navigating = true;
        self.nav_settle_at_s = Some(now_s + 0.11);
        self.bg_dirty = true;
    }

    fn begin_stroke(&mut self, local: Pos2, pen: PenType, settings: &AppSettings, now_s: f64) {
        let (dx, dy) = self.viewport.to_doc(local.x, local.y);
        let Some(doc) = &self.doc else { return };
        let Some(p) = doc.layout.page_at(dx, dy) else {
            return;
        };
        let pr = doc.layout.rects[p];
        let style = self.active_pen_style(pen, settings);
        let cal = settings.pen_cal(pen);
        let mut b = StrokeBuilder::new(style, cal.stabilization, now_ms(), self.viewport.scale);
        b.add(dx - pr.left, dy - pr.top, 0.55, (now_s * 1000.0) as i64);
        self.builder = Some(b);
        self.active_page = p;
        self.stroke_screen_len = 0.0;
        self.hold_pos = local;
        self.hold_since_s = now_s;
        self.shape_override = None;
        self.snapped_line_start = None;
        self.mode = InteractionMode::Pen;
        // NOTA: NÃO marca bg_dirty! O fundo congelado na GPU permanece intocado.
    }

    fn move_stroke(&mut self, local: Pos2, sample_s: f64) {
        let (dx, dy) = self.viewport.to_doc(local.x, local.y);
        let Some(doc) = &self.doc else { return };
        let pr = doc.layout.rects[self.active_page];
        let px = dx - pr.left;
        let py = dy - pr.top;

        if let Some((sx, sy)) = self.snapped_line_start {
            self.shape_override = Some(ShapeFactory::build(ShapeKind::Line, sx, sy, px, py));
            return;
        }

        if let Some(b) = self.builder.as_mut() {
            let step_px = (local - self.last_pointer_screen).length();
            self.stroke_screen_len += step_px;
            if (local - self.hold_pos).length() > 1.8 {
                self.hold_pos = local;
                self.hold_since_s = sample_s;
            }
            b.add(px, py, 0.55, (sample_s * 1000.0) as i64);
        }
    }

    fn begin_erase(&mut self, local: Pos2, settings: &AppSettings) {
        if !self.pending_gpu_strokes.is_empty() {
            self.bake_pending_strokes_now();
        }
        let (dx, dy) = self.viewport.to_doc(local.x, local.y);
        let Some(doc) = &self.doc else { return };
        let p = doc.layout.page_at(dx, dy).unwrap_or(self.current_page);
        let pr = doc.layout.rects[p];
        self.erase_page = p;
        self.erase_session = Some(EraseSession::new(
            settings.eraser_mode(),
            settings.eraser_radius,
        ));
        self.last_erase_doc = Some((dx - pr.left, dy - pr.top));
        self.mode = InteractionMode::Erase;
    }

    fn move_erase(&mut self, local: Pos2, now_s: f64) {
        let (dx, dy) = self.viewport.to_doc(local.x, local.y);
        let p = self.erase_page;
        let Some(doc) = self.doc.as_mut() else {
            return;
        };
        let pr = doc.layout.rects[p];
        let bx = dx - pr.left;
        let by = dy - pr.top;
        let (ax, ay) = self.last_erase_doc.unwrap_or((bx, by));
        self.last_erase_doc = Some((bx, by));

        if let Some(session) = self.erase_session.as_mut() {
            let mut removed_ids = Vec::new();
            let dirty = session.erase(&mut doc.pages[p].model, ax, ay, bx, by, |id| {
                removed_ids.push(id);
            });
            if let Some(area) = dirty {
                for id in removed_ids {
                    doc.removed.insert(gid(p, id));
                }
                doc.pages[p].publish();
                doc.pages[p].dirty = true;
                doc.changed(p, Some(area));
                self.renderer.invalidate_ink_cache();
                self.autosave_at_s = Some(now_s + 4.0);
                self.bg_dirty = true;
            }
        }
    }

    fn begin_laser(&mut self, local: Pos2, settings: &AppSettings) {
        self.active_lasers.push(ActiveLaser {
            xs: vec![local.x],
            ys: vec![local.y],
            color: settings.laser_color,
            width_px: settings.laser_width_dp,
            glow: settings.laser_mode == LaserMode::Glow,
            finished_at_s: None,
        });
        self.mode = InteractionMode::Laser;
    }

    fn move_laser(&mut self, local: Pos2) {
        if let Some(last) = self.active_lasers.last_mut() {
            if let (Some(&lx), Some(&ly)) = (last.xs.last(), last.ys.last()) {
                if (local.x - lx).hypot(local.y - ly) >= 2.2 && last.xs.len() < 4096 {
                    last.xs.push(local.x);
                    last.ys.push(local.y);
                }
            }
        }
    }

    fn begin_shape_drag(&mut self, local: Pos2) {
        let (dx, dy) = self.viewport.to_doc(local.x, local.y);
        let Some(doc) = &self.doc else { return };
        let Some(p) = doc.layout.page_at(dx, dy) else {
            return;
        };
        let pr = doc.layout.rects[p];
        self.shape_drag_page = p;
        self.shape_start_page = (dx - pr.left, dy - pr.top);
        self.shape_end_page = self.shape_start_page;
        self.shape_preview_polys.clear();
        self.mode = InteractionMode::ShapeDrag;
    }

    fn move_shape_drag(&mut self, local: Pos2) {
        let ToolSelection::Shape(kind) = self.tool else {
            return;
        };
        let (dx, dy) = self.viewport.to_doc(local.x, local.y);
        let Some(doc) = &self.doc else { return };
        let pr = doc.layout.rects[self.shape_drag_page];
        let ex = dx - pr.left;
        let ey = dy - pr.top;
        self.shape_end_page = (ex, ey);
        let (sx, sy) = self.shape_start_page;
        if (ex - sx).hypot(ey - sy) >= 18.0 {
            self.shape_preview_polys = ShapeFactory::build(kind, sx, sy, ex, ey);
        }
    }

    fn begin_lasso(&mut self, local: Pos2) {
        if !self.pending_gpu_strokes.is_empty() {
            self.bake_pending_strokes_now();
        }
        self.lasso_xs.clear();
        self.lasso_ys.clear();
        self.lasso_xs.push(local.x);
        self.lasso_ys.push(local.y);
        self.mode = InteractionMode::LassoDraw;
    }

    fn move_lasso(&mut self, local: Pos2) {
        if let (Some(&lx), Some(&ly)) = (self.lasso_xs.last(), self.lasso_ys.last()) {
            if (local.x - lx).hypot(local.y - ly) >= 4.0 {
                self.lasso_xs.push(local.x);
                self.lasso_ys.push(local.y);
            }
        }
    }

    fn hit_test_selection_handle(&self, local: Pos2) -> HandleKind {
        let Some(sb) = self.current_selection_box_screen() else {
            return HandleKind::None;
        };
        let cx = (sb.left + sb.right) * 0.5;
        let cy = (sb.top + sb.bottom) * 0.5;
        let rad = (-self.sel_rot_deg).to_radians();
        let rx = cx + (local.x - cx) * rad.cos() - (local.y - cy) * rad.sin();
        let ry = cy + (local.x - cx) * rad.sin() + (local.y - cy) * rad.cos();
        let r = 16.0;
        let near = |hx: f32, hy: f32| (rx - hx).hypot(ry - hy) <= r;

        if near(cx, sb.top - 26.0) {
            return HandleKind::Rotate;
        }
        if near(sb.left, sb.top) {
            return HandleKind::TopLeft;
        }
        if near(sb.right, sb.top) {
            return HandleKind::TopRight;
        }
        if near(sb.right, sb.bottom) {
            return HandleKind::BottomRight;
        }
        if near(sb.left, sb.bottom) {
            return HandleKind::BottomLeft;
        }
        if sb.width() > 90.0 && sb.height() > 90.0 {
            if near(cx, sb.top) {
                return HandleKind::Top;
            }
            if near(sb.right, cy) {
                return HandleKind::Right;
            }
            if near(cx, sb.bottom) {
                return HandleKind::Bottom;
            }
            if near(sb.left, cy) {
                return HandleKind::Left;
            }
        }
        if sb.inflate(8.0).contains(rx, ry) {
            return HandleKind::Move;
        }
        HandleKind::None
    }

    fn move_selection_transform(&mut self, local: Pos2) {
        let Some(ob) = self.sel_orig_box else {
            return;
        };
        let (dx, dy) = self.viewport.to_doc(local.x, local.y);
        let ddx = dx - self.sel_drag_start_doc.0;
        let ddy = dy - self.sel_drag_start_doc.1;

        match self.sel_handle {
            HandleKind::Move => {
                self.sel_dx = ddx;
                self.sel_dy = ddy;
            }
            HandleKind::Rotate => {
                if let Some(sb) = self.current_selection_box_screen() {
                    let cx = (sb.left + sb.right) * 0.5;
                    let cy = (sb.top + sb.bottom) * 0.5;
                    let mut deg = (local.y - cy).atan2(local.x - cx).to_degrees()
                        - self.sel_rot_start_ang;
                    for snap in [-180.0, -90.0, 0.0, 90.0, 180.0, 270.0] {
                        if (deg - snap).abs() <= 3.5 {
                            deg = snap;
                            break;
                        }
                    }
                    self.sel_rot_deg = deg;
                }
            }
            HandleKind::TopLeft
            | HandleKind::TopRight
            | HandleKind::BottomRight
            | HandleKind::BottomLeft => {
                let hw = (ob.width() * 0.5).max(10.0);
                let sign_x = match self.sel_handle {
                    HandleKind::TopRight | HandleKind::BottomRight => 1.0,
                    _ => -1.0,
                };
                let s = ((hw + sign_x * ddx) / hw).clamp(0.15, 8.0);
                self.sel_sx = s;
                self.sel_sy = s;
            }
            HandleKind::Right | HandleKind::Left => {
                let hw = (ob.width() * 0.5).max(10.0);
                let sign = if self.sel_handle == HandleKind::Right {
                    1.0
                } else {
                    -1.0
                };
                self.sel_sx = ((hw + sign * ddx) / hw).clamp(0.15, 8.0);
            }
            HandleKind::Top | HandleKind::Bottom => {
                let hh = (ob.height() * 0.5).max(10.0);
                let sign = if self.sel_handle == HandleKind::Bottom {
                    1.0
                } else {
                    -1.0
                };
                self.sel_sy = ((hh + sign * ddy) / hh).clamp(0.15, 8.0);
            }
            HandleKind::None => {}
        }
        if self.sel_image.is_some() {
            self.bg_dirty = true;
        }
    }

    fn finish_interaction(&mut self, settings: &AppSettings, now_s: f64) {
        let prev_mode = self.mode;
        self.mode = InteractionMode::None;

        match prev_mode {
            InteractionMode::Pen => {
                let p = self.active_page;
                if let Some(polys) = self.shape_override.take() {
                    let style = self
                        .builder
                        .take()
                        .map(|b| b.style)
                        .unwrap_or_else(|| StrokeStyle::new(PenType::Fineliner, 0xFF1F2329, 4.0));
                    self.snapped_line_start = None;
                    let added = self.build_strokes_from_polys(p, &polys, style);
                    if !added.is_empty() {
                        let edit = Edit::new(vec![], added);
                        self.history.push(vec![PageEdit::new(p, edit.clone())]);
                        self.apply_page_edits(vec![PageEdit::new(p, edit)], now_s);
                    }
                } else if let Some(mut b) = self.builder.take() {
                    let stroke = if let Some(doc) = self.doc.as_mut() {
                        let page = &mut doc.pages[p];
                        let id = page.model.new_id();
                        let z = page.model.new_z();
                        b.finish(id, z)
                    } else {
                        None
                    };
                    if let Some(s) = stroke {
                        if let Some(doc) = self.doc.as_mut() {
                            let page = &mut doc.pages[p];
                            let _ = page.model.add(s.clone());
                            page.publish();
                            page.dirty = true;
                            let edit = Edit::new(vec![], vec![s.clone()]);
                            if let Some(store) = &page.store {
                                store.record(edit.clone());
                            }
                            doc.changed(p, Some(s.bounds));
                            self.renderer.append_committed_stroke(doc, p, &s);
                            self.history.push(vec![PageEdit::new(p, edit)]);
                            self.stats.inc_strokes_committed();
                            self.autosave_at_s = Some(now_s + 4.0);
                            // Mantém o traço recém-escrito na GPU e adia o bake CPU/textura em 400ms
                            // para escrita contínua sem micro-travamentos entre letras!
                            self.pending_gpu_strokes.push((p, s));
                            self.bake_pending_at_s = Some(now_s + 0.40);
                        }
                    }
                }
            }
            InteractionMode::Erase => {
                if let Some(session) = self.erase_session.take() {
                    let edit = session.to_edit();
                    if !edit.is_empty() {
                        let p = self.erase_page;
                        if let Some(doc) = self.doc.as_mut() {
                            if let Some(store) = &doc.pages[p].store {
                                store.record(edit.clone());
                            }
                        }
                        self.history.push(vec![PageEdit::new(p, edit)]);
                    }
                }
                self.last_erase_doc = None;
            }
            InteractionMode::Laser => {
                for l in &mut self.active_lasers {
                    l.finished_at_s = Some(now_s);
                }
            }
            InteractionMode::ShapeDrag => {
                let polys = std::mem::take(&mut self.shape_preview_polys);
                if !polys.is_empty() {
                    let p = self.shape_drag_page;
                    let mut style = self.active_pen_style(PenType::Fineliner, settings);
                    style.tip_sharpness = 0.0;
                    style.tip_flatness = 0.0;
                    let added = self.build_strokes_from_polys(p, &polys, style);
                    if !added.is_empty() {
                        let edit = Edit::new(vec![], added.clone());
                        self.history.push(vec![PageEdit::new(p, edit.clone())]);
                        self.apply_page_edits(vec![PageEdit::new(p, edit)], now_s);
                        self.select_strokes(p, added);
                    }
                }
            }
            InteractionMode::LassoDraw => {
                self.complete_lasso();
            }
            InteractionMode::SelectionTransform => {
                self.commit_selection_transform(now_s);
                self.sel_handle = HandleKind::None;
            }
            InteractionMode::Pan | InteractionMode::None => {}
        }
    }

    /// Consolida em lote os traços recém-escritos no `frame_pixmap` após pausa na escrita.
    fn bake_pending_strokes_now(&mut self) {
        self.bake_pending_at_s = None;
        let batch = std::mem::take(&mut self.pending_gpu_strokes);
        if batch.is_empty() {
            return;
        }
        let cam = self.scaled_camera(self.frame_dpi);
        let rects = match self.doc.as_ref() {
            Some(d) => d.layout.rects.clone(),
            None => {
                self.bg_dirty = true;
                return;
            }
        };
        let Some(pm) = self.frame_pixmap.as_mut() else {
            self.bg_dirty = true;
            return;
        };
        if pm.width() != cam.width || pm.height() != cam.height {
            self.bg_dirty = true;
            return;
        }
        {
            let mut pmut = pm.as_mut();
            for (page_idx, stroke) in &batch {
                if let Some(&pr) = rects.get(*page_idx) {
                    let tr = cam.page_transform(pr);
                    self.renderer.painter.draw_committed(
                        &mut pmut,
                        tr,
                        None,
                        stroke,
                        gid(*page_idx, stroke.id),
                    );
                }
            }
        }
        if let Some(tex) = self.frame_texture.as_mut() {
            let color_image = ColorImage::from_rgba_premultiplied(
                [pm.width() as usize, pm.height() as usize],
                pm.data(),
            );
            tex.set(color_image, TextureOptions::LINEAR);
        } else {
            self.bg_dirty = true;
        }
    }

    fn complete_lasso(&mut self) {
        let xs = std::mem::take(&mut self.lasso_xs);
        let ys = std::mem::take(&mut self.lasso_ys);
        if xs.is_empty() {
            return;
        }
        let rectangular = matches!(
            self.tool,
            ToolSelection::Select { rectangular: true } | ToolSelection::Hand { move_mode: true }
        );
        let Some(doc) = &self.doc else { return };

        let mut s_min_x = f32::INFINITY;
        let mut s_min_y = f32::INFINITY;
        let mut s_max_x = f32::NEG_INFINITY;
        let mut s_max_y = f32::NEG_INFINITY;
        for (&x, &y) in xs.iter().zip(ys.iter()) {
            s_min_x = s_min_x.min(x);
            s_min_y = s_min_y.min(y);
            s_max_x = s_max_x.max(x);
            s_max_y = s_max_y.max(y);
        }
        let screen_span = (s_max_x - s_min_x).hypot(s_max_y - s_min_y);

        // Toque simples (< 8px de arraste) → seleciona texto, imagem ou traço sob o cursor
        if screen_span < 8.0 {
            let (dx, dy) = self.viewport.to_doc(xs[0], ys[0]);
            if let Some(p) = doc.layout.page_at(dx, dy) {
                let pr = doc.layout.rects[p];
                let px = dx - pr.left;
                let py = dy - pr.top;
                if let Some(txt) = doc.pages[p]
                    .model
                    .top_text_at(px, py, 14.0 / self.viewport.scale.max(0.1))
                {
                    self.select_texts(p, vec![txt]);
                    return;
                }
                if let Some(img) = doc.pages[p]
                    .model
                    .top_image_at(px, py, 14.0 / self.viewport.scale)
                {
                    self.select_image(p, img);
                    return;
                }
                let r = 24.0 / self.viewport.scale;
                let hits = doc.pages[p]
                    .model
                    .query(RectBox::of_segment(px, py, px, py, r));
                if let Some(s) = hits
                    .into_iter()
                    .rev()
                    .find(|s| Eraser::hits(s, px, py, px, py, r))
                {
                    self.select_strokes(p, vec![s]);
                }
            }
            return;
        }

        let mut doc_pts = Vec::with_capacity(xs.len());
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for (&sx, &sy) in xs.iter().zip(ys.iter()) {
            let (dx, dy) = self.viewport.to_doc(sx, sy);
            min_x = min_x.min(dx);
            min_y = min_y.min(dy);
            max_x = max_x.max(dx);
            max_y = max_y.max(dy);
            doc_pts.push((dx, dy));
        }

        let center_x = (min_x + max_x) * 0.5;
        let center_y = (min_y + max_y) * 0.5;
        let Some(p) = doc
            .layout
            .page_at(center_x, center_y)
            .or_else(|| doc.layout.nearest_page(center_y))
        else {
            return;
        };
        let pr = doc.layout.rects[p];
        let qbox = RectBox::new(
            min_x - pr.left,
            min_y - pr.top,
            max_x - pr.left,
            max_y - pr.top,
        );
        let poly_local: Vec<(f32, f32)> = doc_pts
            .iter()
            .map(|&(x, y)| (x - pr.left, y - pr.top))
            .collect();

        let candidates = doc.pages[p].model.query(qbox);
        let mut picked = Vec::new();
        for s in candidates {
            let n = s.len();
            let stride = (n / 24).max(1);
            let mut inside_c = 0usize;
            let mut total_c = 0usize;
            for i in (0..n).step_by(stride) {
                total_c += 1;
                let inside = if rectangular || poly_local.len() < 3 {
                    qbox.contains(s.xs[i], s.ys[i])
                } else {
                    point_in_poly(s.xs[i], s.ys[i], &poly_local)
                };
                if inside {
                    inside_c += 1;
                }
            }
            if total_c > 0 && (inside_c * 3 >= total_c || (inside_c >= 1 && total_c <= 4)) {
                picked.push(s);
            }
        }

        let picked_texts: Vec<PageText> = doc.pages[p]
            .model
            .all_texts()
            .into_iter()
            .filter(|t| t.bounds().intersects(qbox))
            .collect();

        if !picked.is_empty() || !picked_texts.is_empty() {
            self.select_items(p, picked, None, picked_texts);
            return;
        }
        for img in doc.pages[p].model.all_images().into_iter().rev() {
            if qbox.contains(img.center_x(), img.center_y()) || img.bounds().intersects(qbox) {
                self.select_image(p, img);
                return;
            }
        }
    }

    fn scaled_camera(&self, dpi: f32) -> Camera {
        let base = self.viewport.camera();
        Camera {
            scale: base.scale * dpi,
            tx: base.tx * dpi,
            ty: base.ty * dpi,
            width: ((base.width as f32) * dpi).round().max(1.0) as u32,
            height: ((base.height as f32) * dpi).round().max(1.0) as u32,
        }
    }

    /// Renderiza a cena estática em HiDPI SOMENTE quando `bg_dirty == true`.
    fn render_static_background_to_egui(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let dpi = ui.ctx().pixels_per_point().clamp(1.0, 2.0);
        let cam = self.scaled_camera(dpi);
        let w = cam.width.max(1);
        let h = cam.height.max(1);

        let size_changed = self
            .frame_pixmap
            .as_ref()
            .map(|p| p.width() != w || p.height() != h)
            .unwrap_or(true)
            || (self.frame_dpi - dpi).abs() > 0.01;

        if size_changed || self.bg_dirty {
            self.frame_dpi = dpi;
            if size_changed {
                self.frame_pixmap = Pixmap::new(w, h);
            }
            // Apenas oculta traços/imagens selecionados na cena estática;
            // tudo que é dinâmico vai direto na GPU em `draw_live_gpu_overlay`!
            let mut static_ov = LiveOverlay::default();
            if self.has_selection() {
                static_ov.selection_active = true;
                static_ov.selection_page = self.sel_page;
                static_ov.hidden_stroke_ids = self.sel_strokes.iter().map(|s| s.id).collect();
                static_ov.hidden_image_id = self.sel_image.as_ref().map(|i| i.id);
                static_ov.preview_image = self.preview_transformed_image();
            }

            if let (Some(pm), Some(doc)) = (self.frame_pixmap.as_mut(), self.doc.as_ref()) {
                self.renderer.draw_frame(
                    pm,
                    doc,
                    cam,
                    self.navigating,
                    self.tiles.as_ref(),
                    &static_ov,
                    Some(&self.stats),
                );
                let color_image = ColorImage::from_rgba_premultiplied(
                    [w as usize, h as usize],
                    pm.data(),
                );
                match &mut self.frame_texture {
                    Some(tex) => tex.set(color_image, TextureOptions::LINEAR),
                    None => {
                        self.frame_texture = Some(ui.ctx().load_texture(
                            "traco_canvas",
                            color_image,
                            TextureOptions::LINEAR,
                        ));
                    }
                }
            }
            self.bg_dirty = false;
        }

        if let Some(tex) = &self.frame_texture {
            ui.painter().image(
                tex.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    }

    /// Editor de texto inline flutuante posicionado exatamente sobre o ponto da folha.
    fn draw_inline_text_editor(&mut self, ctx: &egui::Context, rect: Rect, now_s: f64) {
        let Some(ed) = self.editing_text.as_mut() else {
            return;
        };
        let Some(doc) = &self.doc else {
            return;
        };
        let Some(pr) = doc.layout.rects.get(ed.page) else {
            return;
        };
        let scale = self.viewport.scale;
        let sx = rect.left() + self.viewport.tx + (pr.left + ed.x) * scale;
        let sy = rect.top() + self.viewport.ty + (pr.top + ed.y) * scale;
        let font_px = (ed.font_size * scale).clamp(11.0, 140.0);
        let box_w = (ed.width * scale).clamp(180.0, 560.0);
        let text_col = argb_opaque_egui(ed.color);

        let mut should_commit = false;
        let mut should_cancel = false;

        egui::Area::new(egui::Id::new("inline_text_editor"))
            .fixed_pos(Pos2::new(sx - 6.0, sy - 4.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 18))
                    .stroke(EguiStroke::new(1.25_f32, Color32::from_rgb(0x5B, 0x7C, 0xFF)))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        let resp = ui.add(
                            egui::TextEdit::multiline(&mut ed.buffer)
                                .frame(false)
                                .font(egui::FontId::proportional(font_px))
                                .text_color(text_col)
                                .desired_width(box_w)
                                .desired_rows(1)
                                .hint_text("Digite seu texto…"),
                        );
                        if ed.just_opened {
                            resp.request_focus();
                            ed.just_opened = false;
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            should_commit = true;
                        }
                        if ui.input(|i| {
                            (i.modifiers.ctrl || i.modifiers.command)
                                && i.key_pressed(egui::Key::Enter)
                        }) {
                            should_commit = true;
                        }
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.small_button("Aplicar (Esc)").clicked() {
                                should_commit = true;
                            }
                            if ui.small_button("Cancelar").clicked() {
                                should_cancel = true;
                            }
                        });
                    });
            });

        if should_cancel {
            self.editing_text = None;
        } else if should_commit {
            self.commit_editing_text(now_s);
        }
    }

    /// Camada vetorial ao vivo 100% GPU (`egui::Painter` / `Mesh` via `wgpu`),
    /// com latência sub-milissegundo e Catmull-Rom centrípeto.
    fn draw_live_gpu_overlay(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        settings: &AppSettings,
        now_s: f64,
    ) {
        let painter = ui.painter_at(rect);
        let scale = self.viewport.scale;
        let ox = rect.left() + self.viewport.tx;
        let oy = rect.top() + self.viewport.ty;

        let page_offset = |doc: &DocState, p: usize| -> Option<(f32, f32)> {
            let pr = doc.layout.rects.get(p)?;
            Some((ox + pr.left * scale, oy + pr.top * scale))
        };

        // 0a) Textos persistidos da página (vetoriais na GPU)
        if let Some(doc) = &self.doc {
            let editing_id = self.editing_text.as_ref().and_then(|e| e.existing_id);
            let editing_page = self.editing_text.as_ref().map(|e| e.page);
            for (p_idx, page) in doc.pages.iter().enumerate() {
                if page.texts.is_empty() {
                    continue;
                }
                let Some((px0, py0)) = page_offset(doc, p_idx) else {
                    continue;
                };
                for txt in &page.texts {
                    if editing_page == Some(p_idx) && editing_id == Some(txt.id) {
                        continue;
                    }
                    if self.has_selection()
                        && self.sel_page == p_idx
                        && self.sel_texts.iter().any(|st| st.id == txt.id)
                    {
                        continue;
                    }
                    let pos = Pos2::new(px0 + txt.x * scale, py0 + txt.y * scale);
                    let font_px = (txt.font_size * scale).clamp(8.0, 200.0);
                    painter.text(
                        pos,
                        egui::Align2::LEFT_TOP,
                        &txt.text,
                        egui::FontId::proportional(font_px),
                        argb_opaque_egui(txt.color),
                    );
                }
            }
        }

        // Preview de textos selecionados durante arraste/transformação
        if !self.sel_texts.is_empty() {
            if let Some(doc) = &self.doc {
                if let Some((px0, py0)) = page_offset(doc, self.sel_page) {
                    let scale_avg = (self.sel_sx.abs() + self.sel_sy.abs()) * 0.5;
                    for txt in &self.sel_texts {
                        let pos = Pos2::new(
                            px0 + (txt.x + self.sel_dx) * scale,
                            py0 + (txt.y + self.sel_dy) * scale,
                        );
                        let font_px = (txt.font_size * scale_avg * scale).clamp(8.0, 200.0);
                        painter.text(
                            pos,
                            egui::Align2::LEFT_TOP,
                            &txt.text,
                            egui::FontId::proportional(font_px),
                            argb_opaque_egui(txt.color),
                        );
                    }
                }
            }
        }

        // 0) Traços recém-terminados aguardando bake em lote (mantém escrita contínua a 120+ Hz)
        if !self.pending_gpu_strokes.is_empty() {
            let pending = self.pending_gpu_strokes.clone();
            let rects = self.doc.as_ref().map(|d| d.layout.rects.clone());
            if let Some(rects) = rects {
                for (p, s) in &pending {
                    if let Some(pr) = rects.get(*p) {
                        let px0 = ox + pr.left * scale;
                        let py0 = oy + pr.top * scale;
                        self.draw_gpu_vector_stroke(
                            &painter,
                            px0,
                            py0,
                            scale,
                            &s.style,
                            &s.xs,
                            &s.ys,
                            &s.ps,
                            false,
                        );
                    }
                }
            }
        }

        // 1) Seleção ativa: traços transformados + gizmo na GPU
        if self.has_selection() {
            if let Some(doc) = &self.doc {
                if let Some((px0, py0)) = page_offset(doc, self.sel_page) {
                    let preview = self.preview_transformed_strokes();
                    for s in &preview {
                        self.draw_gpu_vector_stroke(
                            &painter,
                            px0,
                            py0,
                            scale,
                            &s.style,
                            &s.xs,
                            &s.ys,
                            &s.ps,
                            false,
                        );
                    }
                }
            }
            if let Some(sb) = self.current_selection_box_screen() {
                draw_gpu_selection_gizmo(
                    &painter,
                    sb.translate(rect.left(), rect.top()),
                    self.sel_rot_deg,
                );
            }
        }

        // 2) Prévia de forma (arraste da galeria ou Desenhar e Segurar)
        if let Some(polys) = self.shape_override.clone() {
            if let (Some(doc), Some(b)) = (&self.doc, &self.builder) {
                if let Some((px0, py0)) = page_offset(doc, self.active_page) {
                    draw_gpu_polylines(&painter, px0, py0, scale, &polys, &b.style);
                }
            }
        } else if !self.shape_preview_polys.is_empty() {
            if let Some(doc) = &self.doc {
                if let Some((px0, py0)) = page_offset(doc, self.shape_drag_page) {
                    let mut st = self.active_pen_style(PenType::Fineliner, settings);
                    st.tip_sharpness = 0.0;
                    st.tip_flatness = 0.0;
                    draw_gpu_polylines(&painter, px0, py0, scale, &self.shape_preview_polys, &st);
                }
            }
        } else if let Some(b) = self.builder.as_ref() {
            // 3) TRAÇO ATIVO NA GPU (Catmull-Rom + largura variável triangulada)
            if let Some(doc) = &self.doc {
                if let Some((px0, py0)) = page_offset(doc, self.active_page) {
                    let t_draw = Instant::now();
                    let style = b.style;
                    let mut xs = b.xs.clone();
                    let mut ys = b.ys.clone();
                    let mut ps = b.ps.clone();
                    if settings.prediction && xs.len() >= 2 {
                        let n = xs.len();
                        let vx = xs[n - 1] - xs[n - 2];
                        let vy = ys[n - 1] - ys[n - 2];
                        let spd = vx.hypot(vy);
                        if spd > 0.5 && spd < 80.0 {
                            let lp = ps[n - 1];
                            for k in 1..=2 {
                                xs.push(xs[n - 1] + vx * (k as f32 * 0.45));
                                ys.push(ys[n - 1] + vy * (k as f32 * 0.45));
                                ps.push((lp * (1.0 - 0.12 * k as f32)).max(0.05));
                            }
                        }
                    }
                    self.draw_gpu_vector_stroke(
                        &painter, px0, py0, scale, &style, &xs, &ys, &ps, true,
                    );
                    let ns = t_draw.elapsed().as_nanos() as u64;
                    self.stats.record_render(ns as f32 / 1_000_000.0, ns);
                }
            }
        }

        // 4) Laço em andamento
        if self.mode == InteractionMode::LassoDraw && self.lasso_xs.len() >= 2 {
            let rectangular = matches!(self.tool, ToolSelection::Select { rectangular: true });
            let stroke = EguiStroke::new(2.0_f32, Color32::from_rgb(0x5B, 0x7C, 0xFF));
            let fill = Color32::from_rgba_unmultiplied(0x5B, 0x7C, 0xFF, 22);
            if rectangular {
                let x0 = rect.left() + self.lasso_xs[0];
                let y0 = rect.top() + self.lasso_ys[0];
                let x1 = rect.left() + *self.lasso_xs.last().unwrap_or(&self.lasso_xs[0]);
                let y1 = rect.top() + *self.lasso_ys.last().unwrap_or(&self.lasso_ys[0]);
                let r = Rect::from_two_pos(Pos2::new(x0, y0), Pos2::new(x1, y1));
                painter.rect(r, 2.0, fill, stroke, egui::StrokeKind::Middle);
            } else {
                let mut pts: Vec<Pos2> = self
                    .lasso_xs
                    .iter()
                    .zip(self.lasso_ys.iter())
                    .map(|(&x, &y)| Pos2::new(rect.left() + x, rect.top() + y))
                    .collect();
                pts.push(pts[0]);
                painter.add(Shape::line(pts, stroke));
            }
        }

        // 5) Cursor circular da borracha
        if self.mode == InteractionMode::Erase {
            let c = Pos2::new(
                rect.left() + self.last_pointer_screen.x,
                rect.top() + self.last_pointer_screen.y,
            );
            let r = (settings.eraser_radius * scale).max(6.0);
            painter.circle(
                c,
                r,
                Color32::from_rgba_unmultiplied(0x3B, 0x82, 0xF6, 34),
                EguiStroke::new(2.0_f32, Color32::from_rgba_unmultiplied(0x3B, 0x82, 0xF6, 204)),
            );
        }

        // 6) Pulso visual de confirmação de forma
        if let Some((px, py, start)) = self.snap_pulse_start {
            let t = ((now_s - start) / 0.22).clamp(0.0, 1.0) as f32;
            let r = 8.0 + 26.0 * t;
            let a = ((1.0 - t) * 210.0) as u8;
            painter.circle_stroke(
                Pos2::new(rect.left() + px, rect.top() + py),
                r,
                EguiStroke::new(2.4_f32, Color32::from_rgba_unmultiplied(0x5B, 0x7C, 0xFF, a)),
            );
        }

        // 7) Rastros de laser / marcador temporário na GPU
        for l in &self.active_lasers {
            let fade = match l.finished_at_s {
                None => 1.0,
                Some(fin) => {
                    let dt = (now_s - fin) as f32;
                    if dt <= 0.95 {
                        1.0
                    } else {
                        (1.0 - (dt - 0.95) / 0.42).clamp(0.0, 1.0)
                    }
                }
            };
            if fade <= 0.01 || l.xs.len() < 2 {
                continue;
            }
            let pts: Vec<Pos2> = l
                .xs
                .iter()
                .zip(l.ys.iter())
                .map(|(&x, &y)| Pos2::new(rect.left() + x, rect.top() + y))
                .collect();
            let base = argb_opaque_egui(l.color);
            let w = l.width_px.max(3.0);
            if !l.glow {
                let col = Color32::from_rgba_unmultiplied(
                    base.r(),
                    base.g(),
                    base.b(),
                    (200.0 * fade) as u8,
                );
                painter.add(Shape::line(pts, EguiStroke::new(w, col)));
            } else {
                let outer = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), (42.0 * fade) as u8);
                let mid = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), (115.0 * fade) as u8);
                let core = Color32::from_rgba_unmultiplied(255, 255, 255, (245.0 * fade) as u8);
                painter.add(Shape::line(pts.clone(), EguiStroke::new(w * 2.4, outer)));
                painter.add(Shape::line(pts.clone(), EguiStroke::new(w * 1.35, mid)));
                painter.add(Shape::line(pts, EguiStroke::new((w * 0.45).max(2.2), core)));
            }
        }
    }

    /// Triangula e desenha um traço Catmull-Rom de largura variável diretamente na GPU (`Mesh`).
    #[allow(clippy::too_many_arguments)]
    fn draw_gpu_vector_stroke(
        &mut self,
        painter: &egui::Painter,
        px0: f32,
        py0: f32,
        scale: f32,
        style: &StrokeStyle,
        xs: &[f32],
        ys: &[f32],
        ps: &[f32],
        live: bool,
    ) {
        let n = xs.len();
        if n == 0 {
            return;
        }
        let step = (0.7 / scale.max(0.1)).clamp(0.05, 1.0);
        let col = argb_to_egui(style.color);

        if n == 1 {
            let r = (style.width * scale * 0.5).max(0.8);
            painter.circle_filled(Pos2::new(px0 + xs[0] * scale, py0 + ys[0] * scale), r, col);
            return;
        }

        let profile = style.pen.profile();
        if style.dash != 0 || profile.mode == RenderMode::Uniform {
            self.live_widths.clear();
            self.live_widths.resize(n, style.width);
            CurveSampler::sample(xs, ys, &self.live_widths, n, step, &mut self.live_samples, 0);
            let sw = (style.width * scale).max(1.0);
            if style.dash == 0 {
                let pts: Vec<Pos2> = (0..self.live_samples.len())
                    .map(|i| {
                        Pos2::new(
                            px0 + self.live_samples.xs[i] * scale,
                            py0 + self.live_samples.ys[i] * scale,
                        )
                    })
                    .collect();
                painter.add(Shape::line(pts, EguiStroke::new(sw, col)));
            } else {
                let st = EguiStroke::new(sw, col);
                let m = self.live_samples.len();
                for i in 0..(m.saturating_sub(1)) {
                    if style.dash == 1 && (i / 4) % 2 == 1 {
                        continue;
                    }
                    if style.dash == 2 && i % 4 != 0 {
                        continue;
                    }
                    painter.line_segment(
                        [
                            Pos2::new(
                                px0 + self.live_samples.xs[i] * scale,
                                py0 + self.live_samples.ys[i] * scale,
                            ),
                            Pos2::new(
                                px0 + self.live_samples.xs[i + 1] * scale,
                                py0 + self.live_samples.ys[i + 1] * scale,
                            ),
                        ],
                        st,
                    );
                }
            }
            return;
        }

        // Fita vetorial de largura variável triangulada na GPU (`Mesh`)
        StrokeWidth::compute(style, xs, ys, ps, n, &mut self.live_widths, live);
        CurveSampler::sample(xs, ys, &self.live_widths, n, step, &mut self.live_samples, 0);

        let m = self.live_samples.len();
        if m < 2 {
            return;
        }

        let mut mesh = Mesh::default();
        // Calcula normais por segmento e usa média suavizada nos vértices internos (sem vincos!)
        let mut seg_nx = Vec::with_capacity(m - 1);
        let mut seg_ny = Vec::with_capacity(m - 1);
        let mut last_nx = 0.0_f32;
        let mut last_ny = 1.0_f32;
        for i in 0..(m - 1) {
            let dx = (self.live_samples.xs[i + 1] - self.live_samples.xs[i]) * scale;
            let dy = (self.live_samples.ys[i + 1] - self.live_samples.ys[i]) * scale;
            let len = dx.hypot(dy);
            if len > 1e-4 {
                last_nx = -dy / len;
                last_ny = dx / len;
            }
            seg_nx.push(last_nx);
            seg_ny.push(last_ny);
        }

        for i in 0..m {
            let sx = px0 + self.live_samples.xs[i] * scale;
            let sy = py0 + self.live_samples.ys[i] * scale;
            let (nx, ny, miter) = if i == 0 {
                (seg_nx[0], seg_ny[0], 1.0_f32)
            } else if i == m - 1 {
                (seg_nx[m - 2], seg_ny[m - 2], 1.0_f32)
            } else {
                let ax = seg_nx[i - 1] + seg_nx[i];
                let ay = seg_ny[i - 1] + seg_ny[i];
                let len = ax.hypot(ay);
                if len > 1e-4 {
                    let ux = ax / len;
                    let uy = ay / len;
                    let dot = (ux * seg_nx[i] + uy * seg_ny[i]).max(0.5);
                    (ux, uy, (1.0 / dot).min(1.25))
                } else {
                    (seg_nx[i], seg_ny[i], 1.0)
                }
            };
            let r = (self.live_samples.ws[i] * scale * 0.5 * miter).max(0.5);
            let base = mesh.vertices.len() as u32;
            mesh.vertices.push(Vertex {
                pos: Pos2::new(sx - nx * r, sy - ny * r),
                uv: Pos2::ZERO,
                color: col,
            });
            mesh.vertices.push(Vertex {
                pos: Pos2::new(sx + nx * r, sy + ny * r),
                uv: Pos2::ZERO,
                color: col,
            });
            if i > 0 {
                let p = base - 2;
                mesh.indices.extend_from_slice(&[p, p + 1, base, p + 1, base + 1, base]);
            }
        }

        // Tampas arredondadas nas extremidades
        let add_cap = |mesh: &mut Mesh, cx: f32, cy: f32, r: f32| {
            let center_idx = mesh.vertices.len() as u32;
            mesh.vertices.push(Vertex {
                pos: Pos2::new(cx, cy),
                uv: Pos2::ZERO,
                color: col,
            });
            let segs = 12u32;
            for k in 0..=segs {
                let a = 2.0 * PI * k as f32 / segs as f32;
                mesh.vertices.push(Vertex {
                    pos: Pos2::new(cx + r * a.cos(), cy + r * a.sin()),
                    uv: Pos2::ZERO,
                    color: col,
                });
                if k > 0 {
                    mesh.indices.extend_from_slice(&[
                        center_idx,
                        center_idx + k,
                        center_idx + k + 1,
                    ]);
                }
            }
        };

        let r0 = (self.live_samples.ws[0] * scale * 0.5).max(0.5);
        add_cap(
            &mut mesh,
            px0 + self.live_samples.xs[0] * scale,
            py0 + self.live_samples.ys[0] * scale,
            r0,
        );
        let r1 = (self.live_samples.ws[m - 1] * scale * 0.5).max(0.5);
        add_cap(
            &mut mesh,
            px0 + self.live_samples.xs[m - 1] * scale,
            py0 + self.live_samples.ys[m - 1] * scale,
            r1,
        );

        painter.add(Shape::mesh(mesh));
    }
}

fn draw_gpu_polylines(
    painter: &egui::Painter,
    px0: f32,
    py0: f32,
    scale: f32,
    polys: &[Vec<f32>],
    style: &StrokeStyle,
) {
    let col = argb_to_egui(style.color);
    let st = EguiStroke::new((style.width * scale).max(1.2), col);
    for poly in polys {
        let pts: Vec<Pos2> = poly
            .chunks_exact(2)
            .map(|c| Pos2::new(px0 + c[0] * scale, py0 + c[1] * scale))
            .collect();
        if pts.len() >= 2 {
            painter.add(Shape::line(pts, st));
        }
    }
}

fn draw_gpu_selection_gizmo(painter: &egui::Painter, sb: RectBox, rot_deg: f32) {
    let cx = (sb.left + sb.right) * 0.5;
    let cy = (sb.top + sb.bottom) * 0.5;
    let rad = rot_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let rot = |x: f32, y: f32| -> Pos2 {
        let dx = x - cx;
        let dy = y - cy;
        Pos2::new(cx + dx * cos_a - dy * sin_a, cy + dx * sin_a + dy * cos_a)
    };

    let indigo = Color32::from_rgb(0x5B, 0x7C, 0xFF);
    let corners = [
        rot(sb.left, sb.top),
        rot(sb.right, sb.top),
        rot(sb.right, sb.bottom),
        rot(sb.left, sb.bottom),
        rot(sb.left, sb.top),
    ];
    painter.add(Shape::line(
        corners.to_vec(),
        EguiStroke::new(3.0_f32, Color32::from_white_alpha(120)),
    ));
    painter.add(Shape::line(corners.to_vec(), EguiStroke::new(1.8_f32, indigo)));

    let top_mid = rot(cx, sb.top);
    let rot_h = rot(cx, sb.top - 26.0);
    painter.line_segment([top_mid, rot_h], EguiStroke::new(1.8_f32, indigo));

    let draw_h = |pos: Pos2, r: f32| {
        painter.circle(pos, r, Color32::WHITE, EguiStroke::new(2.0_f32, indigo));
    };
    draw_h(rot_h, 6.5);
    for &c in &corners[..4] {
        draw_h(c, 6.5);
    }
    if sb.width() > 90.0 && sb.height() > 90.0 {
        for p in [
            rot(cx, sb.top),
            rot(sb.right, cy),
            rot(cx, sb.bottom),
            rot(sb.left, cy),
        ] {
            draw_h(p, 4.5);
        }
    }
}

fn point_in_poly(x: f32, y: f32, poly: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n.saturating_sub(1);
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let intersect = ((yi > y) != (yj > y))
            && (x < (xj - xi) * (y - yi) / ((yj - yi) + 1e-6) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}
