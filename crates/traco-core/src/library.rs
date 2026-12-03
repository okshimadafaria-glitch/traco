use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::doc::{PageSize, PageSpec, PaperType};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Cores de capa (10 cores), espelhando `CoverColors` em `LibraryScreen.kt`.
pub const COVER_COLORS: [u32; 10] = [
    0xFF1F2330,
    0xFF3F5AE0,
    0xFF1E3A5F,
    0xFF166534,
    0xFF991B1B,
    0xFFB45309,
    0xFF5B21B6,
    0xFF0E7490,
    0xFF475569,
    0xFFD8D3C8,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortOrder {
    Modified,
    Created,
    Name,
}

impl SortOrder {
    pub const ALL: &'static [SortOrder] = &[Self::Modified, Self::Created, Self::Name];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Modified => "Modificação",
            Self::Created => "Criação",
            Self::Name => "Nome",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PageMeta {
    pub id: String,
    pub paper: PaperType,
    pub width: f32,
    pub height: f32,
    pub pdf_index: i32,
}

impl PageMeta {
    pub fn spec(&self) -> PageSpec {
        PageSpec::new(self.width, self.height, self.paper, self.pdf_index)
    }

    pub fn blank(paper: PaperType, size: PageSize, landscape: bool) -> Self {
        let (w, h) = size.dimensions(landscape);
        Self {
            id: Uuid::new_v4().to_string(),
            paper,
            width: w,
            height: h,
            pdf_index: -1,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notebook {
    pub id: String,
    pub title: String,
    pub color: u32,
    pub paper: PaperType,
    pub size: PageSize,
    pub created_at: i64,
    pub updated_at: i64,
    pub favorite: bool,
    pub trashed_at: Option<i64>,
    pub pages: Vec<PageMeta>,
    pub last_page: usize,
    pub pdf_file: Option<String>,
    pub folder: String,
    /// -1 = padrão global; 0 branco, 1 marfim, 2 reciclado, 3 escuro
    pub paper_tone: i32,
}

#[derive(Serialize, Deserialize)]
struct IndexJson {
    #[serde(default = "default_version")]
    version: i32,
    #[serde(default)]
    folders: Vec<String>,
    #[serde(default)]
    notebooks: Vec<NotebookJson>,
}

fn default_version() -> i32 {
    3
}

#[derive(Serialize, Deserialize)]
struct NotebookJson {
    id: String,
    #[serde(default = "default_title")]
    title: String,
    #[serde(default)]
    color: i32,
    #[serde(default)]
    paper: i32,
    #[serde(default)]
    size: i32,
    #[serde(rename = "createdAt", default)]
    created_at: i64,
    #[serde(rename = "updatedAt", default)]
    updated_at: i64,
    #[serde(default)]
    favorite: bool,
    #[serde(rename = "trashedAt", default)]
    trashed_at: Option<i64>,
    #[serde(rename = "lastPage", default)]
    last_page: usize,
    #[serde(rename = "pdfFile", default)]
    pdf_file: Option<String>,
    #[serde(default)]
    folder: String,
    #[serde(rename = "paperTone", default = "default_tone")]
    paper_tone: i32,
    #[serde(default)]
    pages: Vec<PageJson>,
}

fn default_title() -> String {
    "Sem título".to_string()
}

fn default_tone() -> i32 {
    -1
}

#[derive(Serialize, Deserialize)]
struct PageJson {
    id: String,
    #[serde(default)]
    paper: i32,
    #[serde(default)]
    size: Option<i32>,
    #[serde(default)]
    w: Option<f32>,
    #[serde(default)]
    h: Option<f32>,
    #[serde(default = "default_pdf")]
    pdf: i32,
}

fn default_pdf() -> i32 {
    -1
}

/// Diretório de dados padrão do sistema operacional (AppData / XDG / Application Support).
pub fn default_app_data_dir() -> PathBuf {
    if let Some(proj) = directories::ProjectDirs::from("app", "traco", "Traco") {
        proj.data_dir().to_path_buf()
    } else {
        PathBuf::from(".traco_data")
    }
}

/// Diretório padrão de logs e cache do sistema operacional.
pub fn default_app_logs_cache_dir() -> PathBuf {
    if let Some(proj) = directories::ProjectDirs::from("app", "traco", "Traco") {
        proj.cache_dir().to_path_buf()
    } else {
        PathBuf::from(".traco_cache")
    }
}

/// Repositório da biblioteca de cadernos (`index.json` v3), espelhando `LibraryRepository.kt`.
pub struct LibraryRepository {
    pub root: PathBuf,
    pub notebooks: Vec<Notebook>,
    pub folders: Vec<String>,
}

impl LibraryRepository {
    pub const TRASH_RETENTION_MS: i64 = 30 * 24 * 3600 * 1000;

    pub fn open(root: PathBuf) -> Self {
        let _ = fs::create_dir_all(&root);
        let mut repo = Self {
            root,
            notebooks: Vec::new(),
            folders: Vec::new(),
        };
        repo.load();
        repo.purge_old_trash();
        repo
    }

    pub fn open_default() -> Self {
        Self::open(default_app_data_dir().join("library"))
    }

    fn index_path(&self) -> PathBuf {
        self.root.join("index.json")
    }

    pub fn dir_of(&self, notebook_id: &str) -> PathBuf {
        let dir = self.root.join(format!("nb_{notebook_id}"));
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn pdf_of(&self, nb: &Notebook) -> Option<PathBuf> {
        let name = nb.pdf_file.as_ref()?;
        Some(self.dir_of(&nb.id).join(name))
    }

    pub fn get(&self, id: &str) -> Option<&Notebook> {
        self.notebooks.iter().find(|n| n.id == id)
    }

    pub fn load(&mut self) {
        let path = self.index_path();
        if !path.exists() {
            return;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            return;
        };
        match serde_json::from_str::<IndexJson>(&raw) {
            Ok(idx) => {
                self.folders = idx
                    .folders
                    .into_iter()
                    .map(|f| f.trim().to_string())
                    .filter(|f| !f.is_empty())
                    .collect();
                self.notebooks = idx
                    .notebooks
                    .into_iter()
                    .map(|nj| {
                        let nb_size = PageSize::from_id(nj.size);
                        let pages = nj
                            .pages
                            .into_iter()
                            .map(|pj| {
                                let fallback_size =
                                    pj.size.map(PageSize::from_id).unwrap_or(nb_size);
                                PageMeta {
                                    id: pj.id,
                                    paper: PaperType::from_id(pj.paper),
                                    width: pj.w.unwrap_or_else(|| fallback_size.width()),
                                    height: pj.h.unwrap_or_else(|| fallback_size.height()),
                                    pdf_index: pj.pdf,
                                }
                            })
                            .collect();
                        let folder = nj.folder.trim().to_string();
                        if !folder.is_empty() && !self.folders.contains(&folder) {
                            self.folders.push(folder.clone());
                        }
                        Notebook {
                            id: nj.id,
                            title: if nj.title.trim().is_empty() {
                                "Sem título".to_string()
                            } else {
                                nj.title
                            },
                            color: nj.color as u32,
                            paper: PaperType::from_id(nj.paper),
                            size: nb_size,
                            created_at: nj.created_at,
                            updated_at: nj.updated_at,
                            favorite: nj.favorite,
                            trashed_at: nj.trashed_at,
                            pages,
                            last_page: nj.last_page,
                            pdf_file: nj.pdf_file,
                            folder,
                            paper_tone: nj.paper_tone,
                        }
                    })
                    .collect();
            }
            Err(_) => {
                let backup = self
                    .root
                    .join(format!("index.corrupt.{}.json", now_ms()));
                let _ = fs::copy(&path, backup);
            }
        }
    }

    pub fn persist(&self) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        let idx = IndexJson {
            version: 3,
            folders: self.folders.clone(),
            notebooks: self
                .notebooks
                .iter()
                .map(|nb| NotebookJson {
                    id: nb.id.clone(),
                    title: nb.title.clone(),
                    color: nb.color as i32,
                    paper: nb.paper.id(),
                    size: nb.size.id(),
                    created_at: nb.created_at,
                    updated_at: nb.updated_at,
                    favorite: nb.favorite,
                    trashed_at: nb.trashed_at,
                    last_page: nb.last_page,
                    pdf_file: nb.pdf_file.clone(),
                    folder: nb.folder.clone(),
                    paper_tone: nb.paper_tone,
                    pages: nb
                        .pages
                        .iter()
                        .map(|p| PageJson {
                            id: p.id.clone(),
                            paper: p.paper.id(),
                            size: None,
                            w: Some(p.width),
                            h: Some(p.height),
                            pdf: p.pdf_index,
                        })
                        .collect(),
                })
                .collect(),
        };
        let json = serde_json::to_string_pretty(&idx)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        let tmp = self.root.join("index.json.tmp");
        let target = self.index_path();
        {
            let mut file = fs::File::create(&tmp)?;
            io::Write::write_all(&mut file, json.as_bytes())?;
        }
        if fs::rename(&tmp, &target).is_err() {
            let _ = fs::remove_file(&target);
            fs::rename(&tmp, &target)?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create(
        &mut self,
        title: &str,
        color: u32,
        paper: PaperType,
        size: PageSize,
        folder: &str,
        landscape: bool,
        initial_pages: usize,
        paper_tone: i32,
    ) -> Notebook {
        let folder_clean = folder.trim().to_string();
        if !folder_clean.is_empty() && !self.folders.contains(&folder_clean) {
            self.folders.push(folder_clean.clone());
        }
        let count = initial_pages.clamp(1, 100);
        let pages: Vec<PageMeta> = (0..count)
            .map(|_| PageMeta::blank(paper, size, landscape))
            .collect();
        let now = now_ms();
        let nb = Notebook {
            id: Uuid::new_v4().to_string(),
            title: if title.trim().is_empty() {
                "Sem título".to_string()
            } else {
                title.trim().to_string()
            },
            color,
            paper,
            size,
            created_at: now,
            updated_at: now,
            favorite: false,
            trashed_at: None,
            pages,
            last_page: 0,
            pdf_file: None,
            folder: folder_clean,
            paper_tone,
        };
        self.dir_of(&nb.id);
        self.notebooks.insert(0, nb.clone());
        let _ = self.persist();
        nb
    }

    pub fn add(&mut self, nb: Notebook) {
        if !nb.folder.is_empty() && !self.folders.contains(&nb.folder) {
            self.folders.push(nb.folder.clone());
        }
        self.notebooks.insert(0, nb);
        let _ = self.persist();
    }

    pub fn update<F: FnOnce(&mut Notebook)>(&mut self, id: &str, touch: bool, f: F) {
        if let Some(nb) = self.notebooks.iter_mut().find(|n| n.id == id) {
            f(nb);
            if touch {
                nb.updated_at = now_ms();
            }
            let _ = self.persist();
        }
    }

    pub fn rename(&mut self, id: &str, title: &str) {
        let clean = title.trim();
        if clean.is_empty() {
            return;
        }
        self.update(id, true, |nb| nb.title = clean.to_string());
    }

    pub fn set_color(&mut self, id: &str, color: u32) {
        self.update(id, true, |nb| nb.color = color);
    }

    pub fn set_paper_tone(&mut self, id: &str, tone: i32) {
        self.update(id, false, |nb| nb.paper_tone = tone);
    }

    pub fn set_folder(&mut self, id: &str, folder: &str) {
        let clean = folder.trim().to_string();
        if !clean.is_empty() && !self.folders.contains(&clean) {
            self.folders.push(clean.clone());
        }
        self.update(id, false, |nb| nb.folder = clean);
    }

    pub fn add_folder(&mut self, name: &str) {
        let clean = name.trim().to_string();
        if !clean.is_empty() && !self.folders.contains(&clean) {
            self.folders.push(clean);
            let _ = self.persist();
        }
    }

    pub fn remove_folder(&mut self, name: &str) {
        self.folders.retain(|f| f != name);
        for nb in &mut self.notebooks {
            if nb.folder == name {
                nb.folder.clear();
            }
        }
        let _ = self.persist();
    }

    pub fn rename_folder(&mut self, old_name: &str, new_name: &str) {
        let clean = new_name.trim();
        if clean.is_empty() || clean == old_name {
            return;
        }
        for f in &mut self.folders {
            if f == old_name {
                *f = clean.to_string();
            }
        }
        // Remove duplicatas caso já exista pasta com o novo nome
        let mut seen = Vec::with_capacity(self.folders.len());
        for f in self.folders.drain(..) {
            if !seen.contains(&f) {
                seen.push(f);
            }
        }
        self.folders = seen;
        for nb in &mut self.notebooks {
            if nb.folder == old_name {
                nb.folder = clean.to_string();
            }
        }
        let _ = self.persist();
    }

    pub fn toggle_favorite(&mut self, id: &str) {
        self.update(id, false, |nb| nb.favorite = !nb.favorite);
    }

    pub fn touch(&mut self, id: &str) {
        self.update(id, true, |_| {});
    }

    pub fn set_last_page(&mut self, id: &str, index: usize) {
        self.update(id, false, |nb| nb.last_page = index);
    }

    pub fn duplicate(&mut self, id: &str) -> Option<Notebook> {
        let src = self.get(id)?.clone();
        let new_id = Uuid::new_v4().to_string();
        let src_dir = self.dir_of(&src.id);
        let dst_dir = self.dir_of(&new_id);

        if let Some(pdf_name) = &src.pdf_file {
            let s = src_dir.join(pdf_name);
            if s.exists() {
                let _ = fs::copy(&s, dst_dir.join(pdf_name));
            }
        }
        let src_images = src_dir.join("images");
        if src_images.exists() {
            let dst_images = dst_dir.join("images");
            let _ = fs::create_dir_all(&dst_images);
            if let Ok(entries) = fs::read_dir(&src_images) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        if let Some(fname) = p.file_name() {
                            let _ = fs::copy(&p, dst_images.join(fname));
                        }
                    }
                }
            }
        }

        let mut new_pages = Vec::with_capacity(src.pages.len());
        for p in &src.pages {
            let pid = Uuid::new_v4().to_string();
            for ext in ["ink", "journal"] {
                let s = src_dir.join(format!("{}.{ext}", p.id));
                if s.exists() {
                    let _ = fs::copy(&s, dst_dir.join(format!("{pid}.{ext}")));
                }
            }
            new_pages.push(PageMeta {
                id: pid,
                paper: p.paper,
                width: p.width,
                height: p.height,
                pdf_index: p.pdf_index,
            });
        }

        let now = now_ms();
        let copy = Notebook {
            id: new_id,
            title: format!("{} (cópia)", src.title),
            color: src.color,
            paper: src.paper,
            size: src.size,
            created_at: now,
            updated_at: now,
            favorite: false,
            trashed_at: None,
            pages: new_pages,
            last_page: 0,
            pdf_file: src.pdf_file,
            folder: src.folder,
            paper_tone: src.paper_tone,
        };
        self.notebooks.insert(0, copy.clone());
        let _ = self.persist();
        Some(copy)
    }

    pub fn add_page(&mut self, id: &str, after_index: usize) -> Option<usize> {
        let mut inserted = None;
        self.update(id, true, |nb| {
            let ref_page = nb
                .pages
                .get(after_index)
                .or_else(|| nb.pages.last())
                .cloned();
            let new_page = if let Some(r) = ref_page {
                let paper = if r.pdf_index >= 0 {
                    PaperType::Blank
                } else {
                    r.paper
                };
                PageMeta {
                    id: Uuid::new_v4().to_string(),
                    paper,
                    width: r.width,
                    height: r.height,
                    pdf_index: -1,
                }
            } else {
                PageMeta::blank(nb.paper, nb.size, false)
            };
            let idx = (after_index + 1).min(nb.pages.len());
            nb.pages.insert(idx, new_page);
            inserted = Some(idx);
        });
        inserted
    }

    pub fn set_page_paper(&mut self, id: &str, page_index: usize, paper: PaperType) {
        self.update(id, true, |nb| {
            if let Some(p) = nb.pages.get_mut(page_index) {
                p.paper = paper;
            }
        });
    }

    /// Cria um caderno a partir de um arquivo PDF já copiado e com dimensões (em pt) medidas.
    pub fn import_pdf_with_sizes(
        &mut self,
        src_pdf: &Path,
        title: &str,
        color: u32,
        folder: &str,
        page_sizes_pt: &[(f32, f32)],
    ) -> io::Result<Notebook> {
        if page_sizes_pt.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "PDF sem páginas",
            ));
        }
        let nb_id = Uuid::new_v4().to_string();
        let dir = self.dir_of(&nb_id);
        let dst = dir.join("original.pdf");
        if let Err(e) = fs::copy(src_pdf, &dst) {
            let _ = fs::remove_dir_all(&dir);
            return Err(e);
        }
        let k = PageSpec::UNITS_PER_PDF_POINT;
        let pages: Vec<PageMeta> = page_sizes_pt
            .iter()
            .enumerate()
            .map(|(i, &(w, h))| PageMeta {
                id: Uuid::new_v4().to_string(),
                paper: PaperType::Blank,
                width: (w * k).max(100.0),
                height: (h * k).max(100.0),
                pdf_index: i as i32,
            })
            .collect();
        let now = now_ms();
        let nb = Notebook {
            id: nb_id,
            title: if title.trim().is_empty() {
                "PDF importado".to_string()
            } else {
                title.trim().to_string()
            },
            color,
            paper: PaperType::Blank,
            size: PageSize::A4,
            created_at: now,
            updated_at: now,
            favorite: false,
            trashed_at: None,
            pages,
            last_page: 0,
            pdf_file: Some("original.pdf".to_string()),
            folder: folder.trim().to_string(),
            paper_tone: 0,
        };
        self.add(nb.clone());
        Ok(nb)
    }

    pub fn trash(&mut self, id: &str) {
        self.update(id, false, |nb| nb.trashed_at = Some(now_ms()));
    }

    pub fn restore(&mut self, id: &str) {
        self.update(id, false, |nb| nb.trashed_at = None);
    }

    pub fn delete_permanently(&mut self, id: &str) {
        self.notebooks.retain(|n| n.id != id);
        let _ = self.persist();
        let dir = self.root.join(format!("nb_{id}"));
        let _ = fs::remove_dir_all(dir);
    }

    pub fn empty_trash(&mut self) {
        let ids: Vec<String> = self
            .notebooks
            .iter()
            .filter(|n| n.trashed_at.is_some())
            .map(|n| n.id.clone())
            .collect();
        for id in ids {
            self.delete_permanently(&id);
        }
    }

    pub fn purge_old_trash(&mut self) {
        let cutoff = now_ms() - Self::TRASH_RETENTION_MS;
        let ids: Vec<String> = self
            .notebooks
            .iter()
            .filter(|n| n.trashed_at.map(|t| t < cutoff).unwrap_or(false))
            .map(|n| n.id.clone())
            .collect();
        for id in ids {
            self.delete_permanently(&id);
        }
    }
}
