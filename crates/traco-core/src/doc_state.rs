use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;

use crate::doc::{DocumentLayout, PageSpec};
use crate::model::{PageImage, PageText, RectBox, Stroke};
use crate::page_model::{Edit, PageModel};
use crate::store::PageStore;

/// Empacota índice da página (bits superiores) e ID local (40 bits inferiores),
/// espelhando `app.traco.core.doc.gid`.
#[inline]
pub const fn gid(page: usize, id: i64) -> u64 {
    ((page as u64) << 40) | ((id as u64) & 0x00FF_FFFF_FFFF)
}

pub struct DocPage {
    pub index: usize,
    pub id: String,
    pub spec: PageSpec,
    pub model: PageModel,
    pub snapshot: Vec<Stroke>,
    pub images: Vec<PageImage>,
    pub texts: Vec<PageText>,
    pub loaded: bool,
    pub store: Option<PageStore>,
    pub dirty: bool,
}

impl DocPage {
    pub fn new(index: usize, id: String, spec: PageSpec) -> Self {
        Self {
            index,
            id,
            spec,
            model: PageModel::new(),
            snapshot: Vec::new(),
            images: Vec::new(),
            texts: Vec::new(),
            loaded: false,
            store: None,
            dirty: false,
        }
    }

    pub fn publish(&mut self) {
        self.snapshot = self.model.all();
        self.images = self.model.all_images();
        self.texts = self.model.all_texts();
    }
}

/// Ring buffer de invalidação por região, espelhando `InvalidationLog`.
#[derive(Debug, Clone)]
pub struct InvalidationLog {
    capacity: usize,
    versions: Vec<u64>,
    boxes: Vec<RectBox>,
    head: usize,
    count: usize,
    floor: u64,
}

impl InvalidationLog {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1);
        Self {
            capacity: cap,
            versions: vec![0; cap],
            boxes: vec![RectBox::new(0.0, 0.0, 0.0, 0.0); cap],
            head: 0,
            count: 0,
            floor: 0,
        }
    }

    pub fn add(&mut self, version: u64, rect: RectBox) {
        if self.count == self.capacity {
            self.floor = self.versions[self.head];
        } else {
            self.count += 1;
        }
        self.versions[self.head] = version;
        self.boxes[self.head] = rect;
        self.head = (self.head + 1) % self.capacity;
    }

    pub fn is_stale(&self, rect: RectBox, since: u64) -> bool {
        if since < self.floor {
            return true;
        }
        for i in 0..self.count {
            if self.versions[i] > since && self.boxes[i].intersects(rect) {
                return true;
            }
        }
        false
    }
}

/// Estado do documento multi-página, espelhando `DocState`.
pub struct DocState {
    pub layout: DocumentLayout,
    pub pages: Vec<DocPage>,
    pub pdf_file: Option<PathBuf>,
    pub version: u64,
    pub log: InvalidationLog,
    pub removed: HashSet<u64>,
}

impl DocState {
    pub fn new(layout: DocumentLayout, pages: Vec<DocPage>, pdf_file: Option<PathBuf>) -> Self {
        Self {
            layout,
            pages,
            pdf_file,
            version: 1,
            log: InvalidationLog::new(512),
            removed: HashSet::new(),
        }
    }

    pub fn changed(&mut self, page: usize, page_box: Option<RectBox>) {
        self.version += 1;
        let rect = self.layout.rects[page];
        let b = match page_box {
            Some(pb) => pb.translate(rect.left, rect.top),
            None => rect,
        };
        self.log.add(self.version, b);
    }

    pub fn changed_all(&mut self) {
        self.version += 1;
        self.log
            .add(self.version, RectBox::new(-1e9, -1e9, 1e9, 1e9));
    }
}

#[derive(Debug, Clone)]
pub struct PageEdit {
    pub page: usize,
    pub edit: Edit,
}

impl PageEdit {
    pub fn new(page: usize, edit: Edit) -> Self {
        Self { page, edit }
    }
}

/// Histórico multi-página de desfazer/refazer, espelhando `DocHistory`.
#[derive(Debug, Clone)]
pub struct DocHistory {
    limit: usize,
    undo_stack: VecDeque<Vec<PageEdit>>,
    redo_stack: VecDeque<Vec<PageEdit>>,
}

impl Default for DocHistory {
    fn default() -> Self {
        Self::new(1000)
    }
}

impl DocHistory {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn push(&mut self, op: Vec<PageEdit>) {
        let filtered: Vec<PageEdit> = op.into_iter().filter(|e| !e.edit.is_empty()).collect();
        if filtered.is_empty() {
            return;
        }
        self.undo_stack.push_back(filtered);
        if self.undo_stack.len() > self.limit {
            self.undo_stack.pop_front();
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> Option<Vec<PageEdit>> {
        let op = self.undo_stack.pop_back()?;
        let inv: Vec<PageEdit> = op
            .iter()
            .rev()
            .map(|e| PageEdit::new(e.page, e.edit.inverse()))
            .collect();
        self.redo_stack.push_back(op);
        Some(inv)
    }

    pub fn redo(&mut self) -> Option<Vec<PageEdit>> {
        let op = self.redo_stack.pop_back()?;
        self.undo_stack.push_back(op.clone());
        Some(op)
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
