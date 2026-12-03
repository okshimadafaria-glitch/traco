use std::collections::{HashMap, HashSet, VecDeque};

use crate::model::{PageImage, PageText, RectBox, Stroke};

/// Grade espacial uniforme (célula padrão = 256.0), espelhando `SpatialGrid`.
#[derive(Debug, Clone)]
pub struct SpatialGrid {
    cell_size: f32,
    cells: HashMap<u64, Vec<i64>>,
}

impl SpatialGrid {
    pub fn new(cell_size: f32) -> Self {
        Self {
            cell_size,
            cells: HashMap::new(),
        }
    }

    #[inline]
    fn cell(&self, v: f32) -> i32 {
        (v / self.cell_size).floor() as i32
    }

    #[inline]
    fn key(cx: i32, cy: i32) -> u64 {
        ((cx as u32 as u64) << 32) | (cy as u32 as u64)
    }

    pub fn insert(&mut self, id: i64, bounds: RectBox) {
        let x0 = self.cell(bounds.left);
        let x1 = self.cell(bounds.right);
        let y0 = self.cell(bounds.top);
        let y1 = self.cell(bounds.bottom);
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                self.cells.entry(Self::key(cx, cy)).or_default().push(id);
            }
        }
    }

    pub fn remove(&mut self, id: i64, bounds: RectBox) {
        let x0 = self.cell(bounds.left);
        let x1 = self.cell(bounds.right);
        let y0 = self.cell(bounds.top);
        let y1 = self.cell(bounds.bottom);
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                let k = Self::key(cx, cy);
                let remove_bucket = if let Some(bucket) = self.cells.get_mut(&k) {
                    if let Some(pos) = bucket.iter().position(|&v| v == id) {
                        bucket.swap_remove(pos);
                    }
                    bucket.is_empty()
                } else {
                    false
                };
                if remove_bucket {
                    self.cells.remove(&k);
                }
            }
        }
    }

    pub fn query_ids(&self, b: RectBox, seen: &mut HashSet<i64>, out: &mut Vec<i64>) {
        seen.clear();
        out.clear();
        let x0 = self.cell(b.left);
        let x1 = self.cell(b.right);
        let y0 = self.cell(b.top);
        let y1 = self.cell(b.bottom);
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                if let Some(bucket) = self.cells.get(&Self::key(cx, cy)) {
                    for &id in bucket {
                        if seen.insert(id) {
                            out.push(id);
                        }
                    }
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.cells.clear();
    }
}

/// Alteração reversível em uma página, espelhando `app.traco.core.ink.Edit`.
#[derive(Debug, Clone, Default)]
pub struct Edit {
    pub removed: Vec<Stroke>,
    pub added: Vec<Stroke>,
    pub removed_images: Vec<PageImage>,
    pub added_images: Vec<PageImage>,
    pub removed_texts: Vec<PageText>,
    pub added_texts: Vec<PageText>,
}

impl Edit {
    pub fn new(removed: Vec<Stroke>, added: Vec<Stroke>) -> Self {
        Self {
            removed,
            added,
            removed_images: Vec::new(),
            added_images: Vec::new(),
            removed_texts: Vec::new(),
            added_texts: Vec::new(),
        }
    }

    pub fn with_images(
        removed: Vec<Stroke>,
        added: Vec<Stroke>,
        removed_images: Vec<PageImage>,
        added_images: Vec<PageImage>,
    ) -> Self {
        Self {
            removed,
            added,
            removed_images,
            added_images,
            removed_texts: Vec::new(),
            added_texts: Vec::new(),
        }
    }

    pub fn with_texts(removed_texts: Vec<PageText>, added_texts: Vec<PageText>) -> Self {
        Self {
            removed: Vec::new(),
            added: Vec::new(),
            removed_images: Vec::new(),
            added_images: Vec::new(),
            removed_texts,
            added_texts,
        }
    }

    pub fn with_all(
        removed: Vec<Stroke>,
        added: Vec<Stroke>,
        removed_images: Vec<PageImage>,
        added_images: Vec<PageImage>,
        removed_texts: Vec<PageText>,
        added_texts: Vec<PageText>,
    ) -> Self {
        Self {
            removed,
            added,
            removed_images,
            added_images,
            removed_texts,
            added_texts,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.removed.is_empty()
            && self.added.is_empty()
            && self.removed_images.is_empty()
            && self.added_images.is_empty()
            && self.removed_texts.is_empty()
            && self.added_texts.is_empty()
    }

    pub fn inverse(&self) -> Self {
        Self {
            removed: self.added.clone(),
            added: self.removed.clone(),
            removed_images: self.added_images.clone(),
            added_images: self.removed_images.clone(),
            removed_texts: self.added_texts.clone(),
            added_texts: self.removed_texts.clone(),
        }
    }

    pub fn bounds(&self) -> Option<RectBox> {
        let mut acc: Option<RectBox> = None;
        for s in self.removed.iter().chain(self.added.iter()) {
            acc = Some(match acc {
                Some(b) => b.union(s.bounds),
                None => s.bounds,
            });
        }
        for img in self.removed_images.iter().chain(self.added_images.iter()) {
            let ib = img.bounds();
            acc = Some(match acc {
                Some(b) => b.union(ib),
                None => ib,
            });
        }
        for txt in self.removed_texts.iter().chain(self.added_texts.iter()) {
            let tb = txt.bounds();
            acc = Some(match acc {
                Some(b) => b.union(tb),
                None => tb,
            });
        }
        acc
    }
}

/// Modelo de uma página (traços, imagens, textos e índice espacial), espelhando `PageModel`.
#[derive(Debug, Clone)]
pub struct PageModel {
    by_id: HashMap<i64, Stroke>,
    images_by_id: HashMap<i64, PageImage>,
    texts_by_id: HashMap<i64, PageText>,
    grid: SpatialGrid,
    next_id: i64,
    next_z: i64,
}

impl Default for PageModel {
    fn default() -> Self {
        Self::new()
    }
}

impl PageModel {
    pub fn new() -> Self {
        Self {
            by_id: HashMap::new(),
            images_by_id: HashMap::new(),
            texts_by_id: HashMap::new(),
            grid: SpatialGrid::new(256.0),
            next_id: 1,
            next_z: 1,
        }
    }

    pub fn stroke_count(&self) -> usize {
        self.by_id.len()
    }

    pub fn image_count(&self) -> usize {
        self.images_by_id.len()
    }

    pub fn text_count(&self) -> usize {
        self.texts_by_id.len()
    }

    pub fn new_id(&mut self) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn new_z(&mut self) -> i64 {
        let z = self.next_z;
        self.next_z += 1;
        z
    }

    pub fn min_z(&self) -> i64 {
        let mut min_val = 0_i64;
        for s in self.by_id.values() {
            if s.z < min_val {
                min_val = s.z;
            }
        }
        for img in self.images_by_id.values() {
            if img.z < min_val {
                min_val = img.z;
            }
        }
        min_val - 1
    }

    pub fn add(&mut self, s: Stroke) -> Result<(), String> {
        if self.by_id.contains_key(&s.id) {
            return Err(format!("id duplicado {}", s.id));
        }
        if s.id >= self.next_id {
            self.next_id = s.id + 1;
        }
        if s.z >= self.next_z {
            self.next_z = s.z + 1;
        }
        self.grid.insert(s.id, s.bounds);
        self.by_id.insert(s.id, s);
        Ok(())
    }

    pub fn remove(&mut self, id: i64) -> Option<Stroke> {
        let s = self.by_id.remove(&id)?;
        self.grid.remove(s.id, s.bounds);
        Some(s)
    }

    pub fn get(&self, id: i64) -> Option<&Stroke> {
        self.by_id.get(&id)
    }

    pub fn add_image(&mut self, img: PageImage) {
        if img.id >= self.next_id {
            self.next_id = img.id + 1;
        }
        if img.z >= self.next_z {
            self.next_z = img.z + 1;
        }
        self.images_by_id.insert(img.id, img);
    }

    pub fn remove_image(&mut self, id: i64) -> Option<PageImage> {
        self.images_by_id.remove(&id)
    }

    pub fn get_image(&self, id: i64) -> Option<&PageImage> {
        self.images_by_id.get(&id)
    }

    pub fn all_images(&self) -> Vec<PageImage> {
        let mut list: Vec<PageImage> = self.images_by_id.values().cloned().collect();
        list.sort_by_key(|i| (i.z, i.id));
        list
    }

    pub fn top_image_at(&self, x: f32, y: f32, margin: f32) -> Option<PageImage> {
        let list = self.all_images();
        list.into_iter()
            .rev()
            .find(|img| img.contains_point(x, y, margin))
    }

    pub fn add_text(&mut self, txt: PageText) {
        if txt.id >= self.next_id {
            self.next_id = txt.id + 1;
        }
        if txt.z >= self.next_z {
            self.next_z = txt.z + 1;
        }
        self.texts_by_id.insert(txt.id, txt);
    }

    pub fn remove_text(&mut self, id: i64) -> Option<PageText> {
        self.texts_by_id.remove(&id)
    }

    pub fn all_texts(&self) -> Vec<PageText> {
        let mut list: Vec<PageText> = self.texts_by_id.values().cloned().collect();
        list.sort_by_key(|t| (t.z, t.id));
        list
    }

    pub fn top_text_at(&self, x: f32, y: f32, margin: f32) -> Option<PageText> {
        let list = self.all_texts();
        list.into_iter()
            .rev()
            .find(|t| t.contains_point(x, y, margin))
    }

    pub fn query(&self, b: RectBox) -> Vec<Stroke> {
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        self.grid.query_ids(b, &mut seen, &mut ids);
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(s) = self.by_id.get(&id) {
                if s.bounds.intersects(b) {
                    out.push(s.clone());
                }
            }
        }
        out.sort_by_key(|s| (s.z, s.id));
        out
    }

    pub fn all(&self) -> Vec<Stroke> {
        let mut list: Vec<Stroke> = self.by_id.values().cloned().collect();
        list.sort_by_key(|s| (s.z, s.id));
        list
    }

    pub fn apply(&mut self, edit: &Edit) {
        for s in &edit.removed {
            self.remove(s.id);
        }
        for s in &edit.added {
            // Reapply safely even if already present
            if self.by_id.contains_key(&s.id) {
                self.remove(s.id);
            }
            let _ = self.add(s.clone());
        }
        for img in &edit.removed_images {
            self.remove_image(img.id);
        }
        for img in &edit.added_images {
            self.add_image(img.clone());
        }
        for txt in &edit.removed_texts {
            self.remove_text(txt.id);
        }
        for txt in &edit.added_texts {
            self.add_text(txt.clone());
        }
    }

    pub fn load_all(&mut self, strokes: Vec<Stroke>, images: Vec<PageImage>) {
        self.load_all_with_texts(strokes, images, Vec::new());
    }

    pub fn load_all_with_texts(
        &mut self,
        strokes: Vec<Stroke>,
        images: Vec<PageImage>,
        texts: Vec<PageText>,
    ) {
        self.by_id.clear();
        self.images_by_id.clear();
        self.texts_by_id.clear();
        self.grid.clear();
        self.next_id = 1;
        self.next_z = 1;
        for s in strokes {
            let _ = self.add(s);
        }
        for img in images {
            self.add_image(img);
        }
        for txt in texts {
            self.add_text(txt);
        }
    }
}

/// Histórico de desfazer/refazer por página, espelhando `History`.
#[derive(Debug, Clone)]
pub struct History {
    limit: usize,
    undo_stack: VecDeque<Edit>,
    redo_stack: VecDeque<Edit>,
}

impl Default for History {
    fn default() -> Self {
        Self::new(1000)
    }
}

impl History {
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

    pub fn push(&mut self, edit: Edit) {
        if edit.is_empty() {
            return;
        }
        self.undo_stack.push_back(edit);
        if self.undo_stack.len() > self.limit {
            self.undo_stack.pop_front();
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> Option<Edit> {
        let e = self.undo_stack.pop_back()?;
        let inv = e.inverse();
        self.redo_stack.push_back(e);
        Some(inv)
    }

    pub fn redo(&mut self) -> Option<Edit> {
        let e = self.redo_stack.pop_back()?;
        self.undo_stack.push_back(e.clone());
        Some(e)
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
