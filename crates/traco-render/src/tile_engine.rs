use std::collections::VecDeque;
use std::num::NonZeroUsize;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use lru::LruCache;
use tiny_skia::{Color, Pixmap, PixmapPaint, Transform};
use traco_core::diag::InputStats;
use traco_core::doc::{DocumentLayout, PageSpec};
use traco_core::model::RectBox;

use crate::pdf_source::PdfSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub level: i32,
    pub tx: i32,
    pub ty: i32,
}

struct WorkerQueue {
    running: bool,
    wanted_pages: VecDeque<usize>,
    wanted_tiles: VecDeque<TileKey>,
}

/// Motor assíncrono de renderização de páginas PDF otimizado para PC:
/// - Renderiza cada página visível UMA única vez em alta nitidez (1600 px) em `page_bases`;
/// - Ao dar zoom, mantém um cache de página rasterizada no worker para fatiar todos os tiles
///   512×512 em < 0,1 ms sem nunca re-executar `hayro` repetidamente por tile.
pub struct TileEngine {
    pub has_pdf: bool,
    tiles: Arc<Mutex<LruCache<TileKey, Arc<Pixmap>>>>,
    page_bases: Arc<Mutex<LruCache<usize, Arc<Pixmap>>>>,
    queue: Arc<(Mutex<WorkerQueue>, Condvar)>,
}

impl TileEngine {
    pub const SIZE: u32 = 512;
    pub const MAX_TILES: usize = 96;
    pub const MAX_PAGE_BASES: usize = 16;

    pub fn level_for(scale: f32) -> i32 {
        (2.0 * scale.max(0.05).log2() - 1e-3).ceil() as i32
    }

    pub fn level_scale(level: i32) -> f32 {
        2.0_f32.powf(level as f32 * 0.5)
    }

    pub fn doc_rect(key: TileKey) -> RectBox {
        let s = Self::level_scale(key.level);
        let sz = Self::SIZE as f32 / s;
        RectBox::new(
            key.tx as f32 * sz,
            key.ty as f32 * sz,
            (key.tx + 1) as f32 * sz,
            (key.ty + 1) as f32 * sz,
        )
    }

    pub fn new(
        layout: DocumentLayout,
        pdf: Option<Arc<PdfSource>>,
        stats: Option<Arc<InputStats>>,
        on_ready: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Self {
        let has_pdf = pdf.is_some();
        let tiles = Arc::new(Mutex::new(LruCache::new(
            NonZeroUsize::new(Self::MAX_TILES).unwrap_or(NonZeroUsize::MIN),
        )));
        let page_bases = Arc::new(Mutex::new(LruCache::new(
            NonZeroUsize::new(Self::MAX_PAGE_BASES).unwrap_or(NonZeroUsize::MIN),
        )));
        let queue = Arc::new((
            Mutex::new(WorkerQueue {
                running: true,
                wanted_pages: VecDeque::new(),
                wanted_tiles: VecDeque::new(),
            }),
            Condvar::new(),
        ));

        if let Some(pdf_src) = pdf {
            let tiles_c = Arc::clone(&tiles);
            let bases_c = Arc::clone(&page_bases);
            let queue_c = Arc::clone(&queue);
            let _ = thread::Builder::new()
                .name("traco-pdf-tiles".to_string())
                .spawn(move || {
                    worker_loop(layout, pdf_src, tiles_c, bases_c, queue_c, stats, on_ready);
                });
        }

        Self {
            has_pdf,
            tiles,
            page_bases,
            queue,
        }
    }

    pub fn get_page_base(&self, page: usize) -> Option<Arc<Pixmap>> {
        self.page_bases.lock().ok()?.get(&page).cloned()
    }

    pub fn get_tile(&self, key: TileKey) -> Option<Arc<Pixmap>> {
        self.tiles.lock().ok()?.get(&key).cloned()
    }

    pub fn request(&self, base_pages: &[usize], tile_keys: &[TileKey]) {
        if !self.has_pdf {
            return;
        }
        let (lock, cvar) = &*self.queue;
        if let Ok(mut q) = lock.lock() {
            q.wanted_pages.clear();
            q.wanted_tiles.clear();
            q.wanted_pages.extend(base_pages.iter().copied());
            q.wanted_tiles.extend(tile_keys.iter().copied());
            cvar.notify_all();
        }
    }

    pub fn clear_all(&self) {
        if let Ok(mut t) = self.tiles.lock() {
            t.clear();
        }
        if let Ok(mut b) = self.page_bases.lock() {
            b.clear();
        }
    }

    pub fn shutdown(&self) {
        let (lock, cvar) = &*self.queue;
        if let Ok(mut q) = lock.lock() {
            q.running = false;
            cvar.notify_all();
        }
    }
}

impl Drop for TileEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn worker_loop(
    layout: DocumentLayout,
    pdf: Arc<PdfSource>,
    tiles: Arc<Mutex<LruCache<TileKey, Arc<Pixmap>>>>,
    page_bases: Arc<Mutex<LruCache<usize, Arc<Pixmap>>>>,
    queue: Arc<(Mutex<WorkerQueue>, Condvar)>,
    stats: Option<Arc<InputStats>>,
    on_ready: Option<Arc<dyn Fn() + Send + Sync>>,
) {
    let (lock, cvar) = &*queue;
    // Cache local do worker: evita re-rasterizar a mesma página PDF para múltiplos tiles 512px!
    let mut cached_hi: Option<(usize, i32, Pixmap)> = None;

    loop {
        let task = {
            let Ok(mut q) = lock.lock() else {
                break;
            };
            while q.running && q.wanted_pages.is_empty() && q.wanted_tiles.is_empty() {
                q = match cvar.wait(q) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            if !q.running {
                break;
            }
            if let Some(p) = q.wanted_pages.pop_front() {
                WorkItem::PageBase(p)
            } else if let Some(k) = q.wanted_tiles.pop_front() {
                WorkItem::Tile(k)
            } else {
                continue;
            }
        };

        match task {
            WorkItem::PageBase(page_idx) => {
                if page_bases
                    .lock()
                    .ok()
                    .map(|g| g.contains(&page_idx))
                    .unwrap_or(false)
                {
                    continue;
                }
                let Some(spec) = layout.specs.get(page_idx) else {
                    continue;
                };
                if !spec.is_pdf() {
                    continue;
                }
                let pdf_w_pt = spec.width / PageSpec::UNITS_PER_PDF_POINT;
                let scale = (1600.0 / pdf_w_pt.max(1.0)).clamp(0.5, 3.0);
                if let Some(pm) = pdf.render_page_pixmap(spec.pdf_index as usize, scale) {
                    if let Ok(mut g) = page_bases.lock() {
                        g.put(page_idx, Arc::new(pm));
                    }
                    if let Some(st) = &stats {
                        st.inc_tiles_rendered();
                    }
                    if let Some(cb) = &on_ready {
                        cb();
                    }
                } else if let Some(st) = &stats {
                    st.inc_tile_failures();
                }
            }
            WorkItem::Tile(key) => {
                if tiles
                    .lock()
                    .ok()
                    .map(|g| g.contains(&key))
                    .unwrap_or(false)
                {
                    continue;
                }
                let doc_r = TileEngine::doc_rect(key);
                let s = TileEngine::level_scale(key.level);
                let Some(mut pm) = Pixmap::new(TileEngine::SIZE, TileEngine::SIZE) else {
                    continue;
                };
                pm.fill(Color::TRANSPARENT);
                let mut rendered_any = false;
                if let Some(range) = layout.pages_in(doc_r) {
                    for p in range {
                        let spec = layout.specs[p];
                        if !spec.is_pdf() {
                            continue;
                        }
                        let pr = layout.rects[p];
                        if !pr.intersects(doc_r) {
                            continue;
                        }
                        let pdf_w_pt = spec.width / PageSpec::UNITS_PER_PDF_POINT;
                        let max_scale = 2600.0 / pdf_w_pt.max(1.0);
                        let target_pdf_scale = (s * PageSpec::UNITS_PER_PDF_POINT).min(max_scale);

                        let need_render = !matches!(&cached_hi, Some((cp, cl, _)) if *cp == p && *cl == key.level);
                        if need_render {
                            cached_hi = pdf
                                .render_page_pixmap(spec.pdf_index as usize, target_pdf_scale)
                                .map(|img| (p, key.level, img));
                        }
                        if let Some((_, _, ref page_pm)) = cached_hi {
                            let ox = (pr.left - doc_r.left) * s;
                            let oy = (pr.top - doc_r.top) * s;
                            let sc_x = (pr.width() * s) / page_pm.width().max(1) as f32;
                            let sc_y = (pr.height() * s) / page_pm.height().max(1) as f32;
                            pm.draw_pixmap(
                                0,
                                0,
                                page_pm.as_ref(),
                                &PixmapPaint::default(),
                                Transform::from_scale(sc_x, sc_y).post_translate(ox, oy),
                                None,
                            );
                            rendered_any = true;
                        }
                    }
                }
                if rendered_any {
                    if let Ok(mut g) = tiles.lock() {
                        g.put(key, Arc::new(pm));
                    }
                    if let Some(st) = &stats {
                        st.inc_tiles_rendered();
                    }
                    if let Some(cb) = &on_ready {
                        cb();
                    }
                }
            }
        }
    }
}

enum WorkItem {
    PageBase(usize),
    Tile(TileKey),
}
