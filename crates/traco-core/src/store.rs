use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::thread;

use crate::model::{PageImage, PageText, PenType, Stroke, StrokeStyle};
use crate::page_model::Edit;

/// Conteúdo completo de uma página carregada do disco.
#[derive(Debug, Default, Clone)]
pub struct PageContent {
    pub strokes: Vec<Stroke>,
    pub images: Vec<PageImage>,
    pub texts: Vec<PageText>,
}

/// Codec binário compatível com o Android Traço ("TRCP" v1..v4, Big-Endian).
pub struct PageCodec;

impl PageCodec {
    pub const MAGIC: i32 = 0x5452_4350; // "TRCP"
    pub const VERSION: i32 = 4;

    pub fn write<W: Write>(w: W, strokes: &[Stroke], images: &[PageImage]) -> io::Result<()> {
        Self::write_all(w, strokes, images, &[])
    }

    pub fn write_all<W: Write>(
        mut w: W,
        strokes: &[Stroke],
        images: &[PageImage],
        texts: &[PageText],
    ) -> io::Result<()> {
        write_i32(&mut w, Self::MAGIC)?;
        write_i32(&mut w, Self::VERSION)?;
        write_i32(&mut w, strokes.len() as i32)?;
        for s in strokes {
            Self::write_stroke(&mut w, s)?;
        }
        write_i32(&mut w, images.len() as i32)?;
        for img in images {
            Self::write_image(&mut w, img)?;
        }
        write_i32(&mut w, texts.len() as i32)?;
        for txt in texts {
            Self::write_text(&mut w, txt)?;
        }
        w.flush()
    }

    pub fn read_content<R: Read>(mut r: R) -> io::Result<PageContent> {
        let magic = read_i32(&mut r)?;
        if magic != Self::MAGIC {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "assinatura TRCP inválida",
            ));
        }
        let version = read_i32(&mut r)?;
        if version <= 0 || version > Self::VERSION {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("versão TRCP não suportada: {version}"),
            ));
        }
        let stroke_count = read_i32(&mut r)?;
        if !(0..=1_000_000).contains(&stroke_count) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "contagem de traços inválida",
            ));
        }
        let mut strokes = Vec::with_capacity(stroke_count as usize);
        for _ in 0..stroke_count {
            strokes.push(Self::read_stroke(&mut r, version)?);
        }

        let mut images = Vec::new();
        if version >= 2 {
            match read_i32(&mut r) {
                Ok(img_count) => {
                    let safe_count = img_count.clamp(0, 10_000) as usize;
                    images.reserve(safe_count);
                    for _ in 0..safe_count {
                        images.push(Self::read_image(&mut r)?);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {}
                Err(e) => return Err(e),
            }
        }

        let mut texts = Vec::new();
        if version >= 4 {
            match read_i32(&mut r) {
                Ok(txt_count) => {
                    let safe_count = txt_count.clamp(0, 10_000) as usize;
                    texts.reserve(safe_count);
                    for _ in 0..safe_count {
                        texts.push(Self::read_text(&mut r)?);
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {}
                Err(e) => return Err(e),
            }
        }

        Ok(PageContent {
            strokes,
            images,
            texts,
        })
    }

    pub fn write_stroke<W: Write>(w: &mut W, s: &Stroke) -> io::Result<()> {
        write_i64(w, s.id)?;
        write_i64(w, s.z)?;
        write_i64(w, s.created_at)?;
        let pen_and_dash = ((s.style.pen.id() as u8) & 0x0F) | ((s.style.dash & 0x0F) << 4);
        w.write_all(&[pen_and_dash])?;
        write_i32(w, s.style.color as i32)?;
        write_f32(w, s.style.width)?;
        write_f32(w, s.style.pressure_gamma)?;
        write_f32(w, s.style.tip_sharpness)?;
        write_f32(w, s.style.tip_flatness)?;
        write_i32(w, s.len() as i32)?;
        for i in 0..s.len() {
            write_f32(w, s.xs[i])?;
            write_f32(w, s.ys[i])?;
            write_f32(w, s.ps[i])?;
        }
        for &t in &s.ts {
            write_i32(w, t)?;
        }
        Ok(())
    }

    pub fn read_stroke<R: Read>(r: &mut R, version: i32) -> io::Result<Stroke> {
        let id = read_i64(r)?;
        let z = read_i64(r)?;
        let created_at = read_i64(r)?;
        let mut b = [0u8; 1];
        r.read_exact(&mut b)?;
        let pen = PenType::from_id((b[0] & 0x0F) as i32);
        let dash = (b[0] >> 4) & 0x0F;
        let color = read_i32(r)? as u32;
        let width = read_f32(r)?;
        let pressure_gamma = read_f32(r)?;
        let (tip_sharpness, tip_flatness) = if version >= 3 {
            (read_f32(r)?, read_f32(r)?)
        } else {
            (0.5, -1.0)
        };
        let n = read_i32(r)?;
        if !(1..=5_000_000).contains(&n) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("contagem de pontos inválida: {n}"),
            ));
        }
        let n = n as usize;
        let mut xs = Vec::with_capacity(n);
        let mut ys = Vec::with_capacity(n);
        let mut ps = Vec::with_capacity(n);
        let mut ts = Vec::with_capacity(n);
        for _ in 0..n {
            xs.push(read_f32(r)?);
            ys.push(read_f32(r)?);
            ps.push(read_f32(r)?);
        }
        for _ in 0..n {
            ts.push(read_i32(r)?);
        }
        let style = StrokeStyle {
            pen,
            color,
            width,
            pressure_gamma,
            dash,
            tip_sharpness,
            tip_flatness,
        };
        Ok(Stroke::new(id, z, style, xs, ys, ps, ts, created_at))
    }

    pub fn write_image<W: Write>(w: &mut W, img: &PageImage) -> io::Result<()> {
        write_i64(w, img.id)?;
        write_i64(w, img.z)?;
        write_i64(w, img.created_at)?;
        write_java_utf(w, &img.file_name)?;
        write_f32(w, img.x)?;
        write_f32(w, img.y)?;
        write_f32(w, img.width)?;
        write_f32(w, img.height)?;
        write_f32(w, img.rotation_deg)?;
        write_f32(w, img.alpha)?;
        Ok(())
    }

    pub fn read_image<R: Read>(r: &mut R) -> io::Result<PageImage> {
        let id = read_i64(r)?;
        let z = read_i64(r)?;
        let created_at = read_i64(r)?;
        let file_name = read_java_utf(r)?;
        let x = read_f32(r)?;
        let y = read_f32(r)?;
        let width = read_f32(r)?;
        let height = read_f32(r)?;
        let rotation_deg = read_f32(r)?;
        let alpha = read_f32(r)?;
        Ok(PageImage {
            id,
            z,
            file_name,
            x,
            y,
            width,
            height,
            rotation_deg,
            alpha,
            created_at,
        })
    }

    pub fn write_text<W: Write>(w: &mut W, txt: &PageText) -> io::Result<()> {
        write_i64(w, txt.id)?;
        write_i64(w, txt.z)?;
        write_i64(w, txt.created_at)?;
        write_java_utf(w, &txt.text)?;
        write_f32(w, txt.x)?;
        write_f32(w, txt.y)?;
        write_f32(w, txt.width)?;
        write_f32(w, txt.font_size)?;
        write_i32(w, txt.color as i32)?;
        Ok(())
    }

    pub fn read_text<R: Read>(r: &mut R) -> io::Result<PageText> {
        let id = read_i64(r)?;
        let z = read_i64(r)?;
        let created_at = read_i64(r)?;
        let text = read_java_utf(r)?;
        let x = read_f32(r)?;
        let y = read_f32(r)?;
        let width = read_f32(r)?;
        let font_size = read_f32(r)?;
        let color = read_i32(r)? as u32;
        Ok(PageText {
            id,
            z,
            text,
            x,
            y,
            width,
            font_size,
            color,
            created_at,
        })
    }
}

#[derive(Debug, Clone)]
pub struct JournalRecord {
    pub removed_stroke_ids: Vec<i64>,
    pub added_strokes: Vec<Stroke>,
    pub removed_image_ids: Vec<i64>,
    pub added_images: Vec<PageImage>,
    pub removed_text_ids: Vec<i64>,
    pub added_texts: Vec<PageText>,
}

/// Journal append-only com CRC32 compatível com `core/store/PageStore.kt`.
pub struct Journal {
    path: PathBuf,
    writer: Option<BufWriter<File>>,
}

impl Journal {
    pub fn new(path: PathBuf) -> Self {
        Self { path, writer: None }
    }

    pub fn append(&mut self, edit: &Edit) -> io::Result<()> {
        if edit.is_empty() {
            return Ok(());
        }
        let mut payload = Vec::with_capacity(256);
        write_i32(&mut payload, edit.removed.len() as i32)?;
        for s in &edit.removed {
            write_i64(&mut payload, s.id)?;
        }
        write_i32(&mut payload, edit.added.len() as i32)?;
        for s in &edit.added {
            PageCodec::write_stroke(&mut payload, s)?;
        }
        write_i32(&mut payload, edit.removed_images.len() as i32)?;
        for img in &edit.removed_images {
            write_i64(&mut payload, img.id)?;
        }
        write_i32(&mut payload, edit.added_images.len() as i32)?;
        for img in &edit.added_images {
            PageCodec::write_image(&mut payload, img)?;
        }
        write_i32(&mut payload, edit.removed_texts.len() as i32)?;
        for txt in &edit.removed_texts {
            write_i64(&mut payload, txt.id)?;
        }
        write_i32(&mut payload, edit.added_texts.len() as i32)?;
        for txt in &edit.added_texts {
            PageCodec::write_text(&mut payload, txt)?;
        }

        let crc = crc32fast::hash(&payload);
        if self.writer.is_none() {
            if let Some(parent) = self.path.parent() {
                fs::create_dir_all(parent)?;
            }
            let file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)?;
            self.writer = Some(BufWriter::new(file));
        }
        if let Some(w) = self.writer.as_mut() {
            write_i32(w, payload.len() as i32)?;
            write_i32(w, crc as i32)?;
            w.write_all(&payload)?;
            w.flush()?;
        }
        Ok(())
    }

    pub fn read_all_records(path: &Path) -> io::Result<Vec<JournalRecord>> {
        if !path.exists() {
            return Ok(Vec::new());
        }
        let file = File::open(path)?;
        let mut r = BufReader::new(file);
        let mut out = Vec::new();

        loop {
            let size = match read_i32(&mut r) {
                Ok(v) => v,
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
                Err(_) => break,
            };
            let expected_crc = match read_i32(&mut r) {
                Ok(v) => v as u32,
                Err(_) => break,
            };
            if size <= 0 || size > 256 * 1024 * 1024 {
                break;
            }
            let mut payload = vec![0u8; size as usize];
            if r.read_exact(&mut payload).is_err() {
                break;
            }
            if crc32fast::hash(&payload) != expected_crc {
                break;
            }

            let mut cur = io::Cursor::new(&payload);
            let Ok(rem_s_count) = read_i32(&mut cur) else {
                break;
            };
            let mut removed_stroke_ids = Vec::with_capacity(rem_s_count.max(0) as usize);
            let mut ok = true;
            for _ in 0..rem_s_count.max(0) {
                match read_i64(&mut cur) {
                    Ok(id) => removed_stroke_ids.push(id),
                    Err(_) => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                break;
            }

            let Ok(add_s_count) = read_i32(&mut cur) else {
                break;
            };
            let mut added_strokes = Vec::with_capacity(add_s_count.max(0) as usize);
            for _ in 0..add_s_count.max(0) {
                match PageCodec::read_stroke(&mut cur, PageCodec::VERSION) {
                    Ok(s) => added_strokes.push(s),
                    Err(_) => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                break;
            }

            let mut removed_image_ids = Vec::new();
            let mut added_images = Vec::new();
            if (cur.position() as usize) < payload.len() {
                if let Ok(rem_i_count) = read_i32(&mut cur) {
                    for _ in 0..rem_i_count.max(0) {
                        if let Ok(id) = read_i64(&mut cur) {
                            removed_image_ids.push(id);
                        }
                    }
                }
                if let Ok(add_i_count) = read_i32(&mut cur) {
                    for _ in 0..add_i_count.max(0) {
                        if let Ok(img) = PageCodec::read_image(&mut cur) {
                            added_images.push(img);
                        }
                    }
                }
            }

            let mut removed_text_ids = Vec::new();
            let mut added_texts = Vec::new();
            if (cur.position() as usize) < payload.len() {
                if let Ok(rem_t_count) = read_i32(&mut cur) {
                    for _ in 0..rem_t_count.max(0) {
                        if let Ok(id) = read_i64(&mut cur) {
                            removed_text_ids.push(id);
                        }
                    }
                }
                if let Ok(add_t_count) = read_i32(&mut cur) {
                    for _ in 0..add_t_count.max(0) {
                        if let Ok(txt) = PageCodec::read_text(&mut cur) {
                            added_texts.push(txt);
                        }
                    }
                }
            }

            out.push(JournalRecord {
                removed_stroke_ids,
                added_strokes,
                removed_image_ids,
                added_images,
                removed_text_ids,
                added_texts,
            });
        }
        Ok(out)
    }

    pub fn clear(&mut self) {
        self.writer = None;
        let _ = fs::remove_file(&self.path);
    }

    pub fn close(&mut self) {
        if let Some(mut w) = self.writer.take() {
            let _ = w.flush();
        }
    }
}

/// Executor dedicado de E/S em background (`traco-io`), espelhando o executor single-thread do Android.
#[derive(Clone)]
pub struct IoExecutor {
    tx: Sender<Box<dyn FnOnce() + Send>>,
}

impl IoExecutor {
    pub fn new(name: &str) -> Self {
        let (tx, rx) = mpsc::channel::<Box<dyn FnOnce() + Send>>();
        let _ = thread::Builder::new().name(name.to_string()).spawn(move || {
            while let Ok(job) = rx.recv() {
                job();
            }
        });
        Self { tx }
    }

    pub fn submit<F: FnOnce() + Send + 'static>(&self, f: F) {
        let _ = self.tx.send(Box::new(f));
    }

    pub fn flush(&self) {
        let (tx, rx) = mpsc::channel();
        let _ = self.tx.send(Box::new(move || {
            let _ = tx.send(());
        }));
        let _ = rx.recv();
    }
}

/// Persistência de uma página (`.ink` + `.journal` + escrita atômica com fsync),
/// espelhando `app.traco.core.store.PageStore`.
pub struct PageStore {
    ink_path: PathBuf,
    tmp_path: PathBuf,
    journal_path: PathBuf,
    io: IoExecutor,
}

impl PageStore {
    pub fn new(dir: &Path, page_id: &str, io: IoExecutor) -> Self {
        Self {
            ink_path: dir.join(format!("{page_id}.ink")),
            tmp_path: dir.join(format!("{page_id}.ink.tmp")),
            journal_path: dir.join(format!("{page_id}.journal")),
            io,
        }
    }

    pub fn load_content(&self) -> io::Result<PageContent> {
        let mut stroke_map: HashMap<i64, Stroke> = HashMap::new();
        let mut image_map: HashMap<i64, PageImage> = HashMap::new();
        let mut text_map: HashMap<i64, PageText> = HashMap::new();

        if self.ink_path.exists() {
            if let Ok(file) = File::open(&self.ink_path) {
                let reader = BufReader::with_capacity(64 * 1024, file);
                if let Ok(content) = PageCodec::read_content(reader) {
                    for s in content.strokes {
                        stroke_map.insert(s.id, s);
                    }
                    for img in content.images {
                        image_map.insert(img.id, img);
                    }
                    for txt in content.texts {
                        text_map.insert(txt.id, txt);
                    }
                }
            }
        }

        if let Ok(records) = Journal::read_all_records(&self.journal_path) {
            for rec in records {
                for id in rec.removed_stroke_ids {
                    stroke_map.remove(&id);
                }
                for s in rec.added_strokes {
                    stroke_map.insert(s.id, s);
                }
                for id in rec.removed_image_ids {
                    image_map.remove(&id);
                }
                for img in rec.added_images {
                    image_map.insert(img.id, img);
                }
                for id in rec.removed_text_ids {
                    text_map.remove(&id);
                }
                for txt in rec.added_texts {
                    text_map.insert(txt.id, txt);
                }
            }
        }

        let mut strokes: Vec<Stroke> = stroke_map.into_values().collect();
        strokes.sort_by_key(|s| (s.z, s.id));
        let mut images: Vec<PageImage> = image_map.into_values().collect();
        images.sort_by_key(|i| (i.z, i.id));
        let mut texts: Vec<PageText> = text_map.into_values().collect();
        texts.sort_by_key(|t| (t.z, t.id));
        Ok(PageContent {
            strokes,
            images,
            texts,
        })
    }

    pub fn record(&self, edit: Edit) {
        if edit.is_empty() {
            return;
        }
        let jpath = self.journal_path.clone();
        self.io.submit(move || {
            let mut j = Journal::new(jpath);
            let _ = j.append(&edit);
            j.close();
        });
    }

    pub fn save_snapshot(&self, strokes: Vec<Stroke>, images: Vec<PageImage>) {
        self.save_snapshot_with_texts(strokes, images, Vec::new());
    }

    pub fn save_snapshot_with_texts(
        &self,
        strokes: Vec<Stroke>,
        images: Vec<PageImage>,
        texts: Vec<PageText>,
    ) {
        let ink = self.ink_path.clone();
        let tmp = self.tmp_path.clone();
        let jpath = self.journal_path.clone();
        self.io.submit(move || {
            let _ = Self::write_snapshot_sync(&ink, &tmp, &jpath, &strokes, &images, &texts);
        });
    }

    pub fn save_snapshot_sync(&self, strokes: &[Stroke], images: &[PageImage]) -> io::Result<()> {
        Self::write_snapshot_sync(
            &self.ink_path,
            &self.tmp_path,
            &self.journal_path,
            strokes,
            images,
            &[],
        )
    }

    fn write_snapshot_sync(
        ink_path: &Path,
        tmp_path: &Path,
        journal_path: &Path,
        strokes: &[Stroke],
        images: &[PageImage],
        texts: &[PageText],
    ) -> io::Result<()> {
        if let Some(parent) = ink_path.parent() {
            fs::create_dir_all(parent)?;
        }
        {
            let file = File::create(tmp_path)?;
            let mut writer = BufWriter::with_capacity(64 * 1024, file);
            PageCodec::write_all(&mut writer, strokes, images, texts)?;
            let inner = writer.into_inner().map_err(|e| e.into_error())?;
            inner.sync_all()?;
        }
        if fs::rename(tmp_path, ink_path).is_err() {
            let _ = fs::remove_file(ink_path);
            fs::rename(tmp_path, ink_path)?;
        }
        let _ = fs::remove_file(journal_path);
        Ok(())
    }

    pub fn delete_files(&self) {
        let ink = self.ink_path.clone();
        let tmp = self.tmp_path.clone();
        let jpath = self.journal_path.clone();
        self.io.submit(move || {
            let _ = fs::remove_file(ink);
            let _ = fs::remove_file(tmp);
            let _ = fs::remove_file(jpath);
        });
    }
}

#[inline]
fn write_i32<W: Write>(w: &mut W, v: i32) -> io::Result<()> {
    w.write_all(&v.to_be_bytes())
}

#[inline]
fn write_i64<W: Write>(w: &mut W, v: i64) -> io::Result<()> {
    w.write_all(&v.to_be_bytes())
}

#[inline]
fn write_f32<W: Write>(w: &mut W, v: f32) -> io::Result<()> {
    w.write_all(&v.to_be_bytes())
}

#[inline]
fn read_i32<R: Read>(r: &mut R) -> io::Result<i32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(i32::from_be_bytes(b))
}

#[inline]
fn read_i64<R: Read>(r: &mut R) -> io::Result<i64> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b)?;
    Ok(i64::from_be_bytes(b))
}

#[inline]
fn read_f32<R: Read>(r: &mut R) -> io::Result<f32> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b)?;
    Ok(f32::from_be_bytes(b))
}

fn write_java_utf<W: Write>(w: &mut W, s: &str) -> io::Result<()> {
    let bytes = s.as_bytes();
    if bytes.len() > u16::MAX as usize {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "string excede 65535 bytes",
        ));
    }
    w.write_all(&(bytes.len() as u16).to_be_bytes())?;
    w.write_all(bytes)
}

fn read_java_utf<R: Read>(r: &mut R) -> io::Result<String> {
    let mut len_b = [0u8; 2];
    r.read_exact(&mut len_b)?;
    let len = u16::from_be_bytes(len_b) as usize;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    String::from_utf8(buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}
