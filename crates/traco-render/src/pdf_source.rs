use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;

use hayro::{InterpreterSettings, Pdf, RenderSettings, render};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

/// Fonte de leitura e rasterização de PDF em Rust puro (`hayro`),
/// espelhando `render/PdfSource.kt`.
pub struct PdfSource {
    pdf: Pdf,
}

impl PdfSource {
    pub fn open(path: &Path) -> io::Result<Self> {
        let bytes = fs::read(path)?;
        let data: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(bytes);
        let pdf = Pdf::new(data).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Não foi possível abrir PDF: {e:?}"),
            )
        })?;
        Ok(Self { pdf })
    }

    pub fn page_count(&self) -> usize {
        self.pdf.pages().len()
    }

    /// Retorna `(width, height)` em pontos PDF (1/72 pol) para cada página.
    pub fn page_sizes_pt(&self) -> Vec<(f32, f32)> {
        self.pdf
            .pages()
            .iter()
            .map(|p| {
                let (w, h) = p.render_dimensions();
                (w, h)
            })
            .collect()
    }

    pub fn page_sizes_from_file(path: &Path) -> io::Result<Vec<(f32, f32)>> {
        let src = Self::open(path)?;
        Ok(src.page_sizes_pt())
    }

    /// Rasteriza uma página PDF completa na escala fornecida (`x_scale`, `y_scale` em px/pt).
    pub fn render_page_pixmap(&self, page_index: usize, scale: f32) -> Option<Pixmap> {
        let page = self.pdf.pages().get(page_index)?;
        let (pw, ph) = page.render_dimensions();
        let w = (pw * scale).round().max(1.0) as u16;
        let h = (ph * scale).round().max(1.0) as u16;
        let settings = RenderSettings {
            x_scale: scale,
            y_scale: scale,
            width: Some(w),
            height: Some(h),
            ..RenderSettings::default()
        };
        let interp = InterpreterSettings::default();
        let rendered = render(page, &interp, &settings);
        let rw = rendered.width() as u32;
        let rh = rendered.height() as u32;
        let mut pm = Pixmap::new(rw, rh)?;
        // Fundo branco + cópia dos pixels premultiplicados RGBA
        let src = rendered.data_as_u8_slice();
        let dst = pm.data_mut();
        if src.len() == dst.len() {
            for i in (0..dst.len()).step_by(4) {
                let a = src[i + 3] as u32;
                let inv_a = 255 - a;
                // Compor sobre branco (premultiplied)
                dst[i] = (src[i] as u32 + inv_a).min(255) as u8;
                dst[i + 1] = (src[i + 1] as u32 + inv_a).min(255) as u8;
                dst[i + 2] = (src[i + 2] as u32 + inv_a).min(255) as u8;
                dst[i + 3] = 255;
            }
        }
        Some(pm)
    }

    /// Renderiza um recorte de página PDF (para `TileEngine` de 512×512).
    pub fn render_into(
        &self,
        page_index: usize,
        dst: &mut Pixmap,
        page_scale: f32,
        offset_x: f32,
        offset_y: f32,
    ) -> bool {
        let Some(full) = self.render_page_pixmap(page_index, page_scale) else {
            return false;
        };
        dst.draw_pixmap(
            offset_x.round() as i32,
            offset_y.round() as i32,
            full.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        true
    }
}
