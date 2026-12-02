use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

use pdf_writer::{Content, Finish, Name, Pdf, Rect as PdfRect, Ref};
use tiny_skia::{Color, FilterQuality, PathSegment, Pixmap, PixmapPaint, Transform};
use traco_core::doc::PageSpec;
use traco_core::model::{PageImage, Stroke};

use crate::paper_painter::PaperPainter;
use crate::pdf_source::PdfSource;
use crate::scene_renderer::load_image_as_pixmap;
use crate::stroke_painter::StrokePainter;

/// Exportador de caderno em PDF vetorial (fundo PDF a 200 DPI + tinta em vetor)
/// e de página em PNG (`1.25x`), espelhando `render/Exporter.kt`.
pub struct Exporter<'a> {
    pub specs: &'a [PageSpec],
    pub strokes: &'a [Vec<Stroke>],
    pub images: &'a [Vec<PageImage>],
    pub pdf_file: Option<&'a Path>,
    pub notebook_dir: Option<&'a Path>,
    pub paper_tone: i32,
}

impl<'a> Exporter<'a> {
    const PT_PER_UNIT: f32 = 72.0 / 254.0;

    pub fn export_png(&self, page_index: usize, out_path: &Path, scale: f32) -> io::Result<()> {
        let spec = *self.specs.get(page_index).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "índice de página inválido")
        })?;
        let w = (spec.width * scale).round().max(1.0) as u32;
        let h = (spec.height * scale).round().max(1.0) as u32;
        let mut pm = Pixmap::new(w, h)
            .ok_or_else(|| io::Error::new(io::ErrorKind::Other, "falha ao alocar pixmap PNG"))?;
        pm.fill(Color::WHITE);

        if spec.is_pdf() {
            if let Some(pdf_path) = self.pdf_file {
                if let Ok(src) = PdfSource::open(pdf_path) {
                    let pdf_scale = scale * PageSpec::UNITS_PER_PDF_POINT;
                    src.render_into(spec.pdf_index as usize, &mut pm, pdf_scale, 0.0, 0.0);
                }
            }
        } else {
            let paper = PaperPainter::new();
            let mut pmut = pm.as_mut();
            paper.draw_screen(&mut pmut, spec, 0.0, 0.0, scale, self.paper_tone, false, false);
        }

        let tr = Transform::from_scale(scale, scale);

        // Imagens inseridas
        if let (Some(dir), Some(imgs)) = (self.notebook_dir, self.images.get(page_index)) {
            for img in imgs {
                let p = dir.join("images").join(&img.file_name);
                if let Some(ipm) = load_image_as_pixmap(&p) {
                    let sx = img.width / ipm.width().max(1) as f32;
                    let sy = img.height / ipm.height().max(1) as f32;
                    let local = if img.rotation_deg.abs() > 0.01 {
                        Transform::from_scale(sx, sy)
                            .post_translate(-img.width * 0.5, -img.height * 0.5)
                            .post_rotate(img.rotation_deg)
                            .post_translate(img.center_x(), img.center_y())
                    } else {
                        Transform::from_scale(sx, sy).post_translate(img.x, img.y)
                    };
                    pm.draw_pixmap(
                        0,
                        0,
                        ipm.as_ref(),
                        &PixmapPaint {
                            opacity: img.alpha.clamp(0.0, 1.0),
                            quality: FilterQuality::Bilinear,
                            ..PixmapPaint::default()
                        },
                        local.post_concat(tr),
                        None,
                    );
                }
            }
        }

        // Tinta consolidada
        if let Some(page_strokes) = self.strokes.get(page_index) {
            let mut painter = StrokePainter::new();
            let mut pmut = pm.as_mut();
            for s in page_strokes {
                painter.draw_committed(&mut pmut, tr, None, s, s.id as u64);
            }
        }

        let png = pm
            .encode_png()
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;
        let mut f = File::create(out_path)?;
        f.write_all(&png)?;
        Ok(())
    }

    pub fn export_pdf(&self, out_path: &Path, pdf_dpi: f32) -> io::Result<()> {
        let mut pdf = Pdf::new();
        let catalog_id = Ref::new(1);
        let page_tree_id = Ref::new(2);
        let mut next_id = 3_i32;

        let pdf_source = self.pdf_file.and_then(|p| PdfSource::open(p).ok());
        let paper = PaperPainter::new();
        let mut stroke_painter = StrokePainter::new();
        let mut page_ids = Vec::with_capacity(self.specs.len());

        for (i, &spec) in self.specs.iter().enumerate() {
            let page_id = Ref::new(next_id);
            next_id += 1;
            let content_id = Ref::new(next_id);
            next_id += 1;
            page_ids.push(page_id);

            let w_pt = (spec.width * Self::PT_PER_UNIT).max(1.0);
            let h_pt = (spec.height * Self::PT_PER_UNIT).max(1.0);

            let mut xobjects: Vec<(String, Ref)> = Vec::new();
            let mut content = Content::new();

            // 1) Fundo da página (PDF original rasterizado a pdf_dpi OU papel rasterizado limpo)
            let bg_scale = if spec.is_pdf() {
                pdf_dpi / 254.0
            } else {
                150.0 / 254.0
            };
            let bg_w = (spec.width * bg_scale).round().max(1.0) as u32;
            let bg_h = (spec.height * bg_scale).round().max(1.0) as u32;

            if let Some(mut bg_pm) = Pixmap::new(bg_w, bg_h) {
                bg_pm.fill(Color::WHITE);
                if spec.is_pdf() {
                    if let Some(src) = &pdf_source {
                        let pdf_scale = bg_scale * PageSpec::UNITS_PER_PDF_POINT;
                        src.render_into(spec.pdf_index as usize, &mut bg_pm, pdf_scale, 0.0, 0.0);
                    }
                } else {
                    let mut pmut = bg_pm.as_mut();
                    paper.draw_screen(
                        &mut pmut,
                        spec,
                        0.0,
                        0.0,
                        bg_scale,
                        self.paper_tone,
                        false,
                        false,
                    );
                }

                // Imagens da página compostas no fundo antes da tinta vetorial
                if let (Some(dir), Some(imgs)) = (self.notebook_dir, self.images.get(i)) {
                    let tr = Transform::from_scale(bg_scale, bg_scale);
                    for img in imgs {
                        let p = dir.join("images").join(&img.file_name);
                        if let Some(ipm) = load_image_as_pixmap(&p) {
                            let sx = img.width / ipm.width().max(1) as f32;
                            let sy = img.height / ipm.height().max(1) as f32;
                            let local = if img.rotation_deg.abs() > 0.01 {
                                Transform::from_scale(sx, sy)
                                    .post_translate(-img.width * 0.5, -img.height * 0.5)
                                    .post_rotate(img.rotation_deg)
                                    .post_translate(img.center_x(), img.center_y())
                            } else {
                                Transform::from_scale(sx, sy).post_translate(img.x, img.y)
                            };
                            bg_pm.draw_pixmap(
                                0,
                                0,
                                ipm.as_ref(),
                                &PixmapPaint {
                                    opacity: img.alpha.clamp(0.0, 1.0),
                                    quality: FilterQuality::Bilinear,
                                    ..PixmapPaint::default()
                                },
                                local.post_concat(tr),
                                None,
                            );
                        }
                    }
                }

                let img_ref = Ref::new(next_id);
                next_id += 1;
                let rgb = pixmap_to_jpeg_bytes(&bg_pm);
                let mut xobj = pdf.image_xobject(img_ref, &rgb);
                xobj.filter(pdf_writer::Filter::DctDecode);
                xobj.width(bg_w as i32);
                xobj.height(bg_h as i32);
                xobj.color_space().device_rgb();
                xobj.bits_per_component(8);
                xobj.finish();

                let name = format!("BG{i}");
                content.save_state();
                content.transform([w_pt, 0.0, 0.0, h_pt, 0.0, 0.0]);
                content.x_object(Name(name.as_bytes()));
                content.restore_state();
                xobjects.push((name, img_ref));
            }

            // 2) Tinta vetorial pura sobre a página
            if let Some(page_strokes) = self.strokes.get(i) {
                content.save_state();
                content.rect(0.0, 0.0, w_pt, h_pt);
                content.clip_nonzero();
                content.end_path();

                for s in page_strokes {
                    let Some((path, is_fill)) = stroke_painter.build_committed_path(s) else {
                        continue;
                    };
                    let r = ((s.style.color >> 16) & 0xFF) as f32 / 255.0;
                    let g = ((s.style.color >> 8) & 0xFF) as f32 / 255.0;
                    let b = (s.style.color & 0xFF) as f32 / 255.0;

                    for seg in path.segments() {
                        match seg {
                            PathSegment::MoveTo(pt) => {
                                content.move_to(
                                    pt.x * Self::PT_PER_UNIT,
                                    h_pt - pt.y * Self::PT_PER_UNIT,
                                );
                            }
                            PathSegment::LineTo(pt) => {
                                content.line_to(
                                    pt.x * Self::PT_PER_UNIT,
                                    h_pt - pt.y * Self::PT_PER_UNIT,
                                );
                            }
                            PathSegment::QuadTo(c, pt) => {
                                content.cubic_to(
                                    c.x * Self::PT_PER_UNIT,
                                    h_pt - c.y * Self::PT_PER_UNIT,
                                    c.x * Self::PT_PER_UNIT,
                                    h_pt - c.y * Self::PT_PER_UNIT,
                                    pt.x * Self::PT_PER_UNIT,
                                    h_pt - pt.y * Self::PT_PER_UNIT,
                                );
                            }
                            PathSegment::CubicTo(c1, c2, pt) => {
                                content.cubic_to(
                                    c1.x * Self::PT_PER_UNIT,
                                    h_pt - c1.y * Self::PT_PER_UNIT,
                                    c2.x * Self::PT_PER_UNIT,
                                    h_pt - c2.y * Self::PT_PER_UNIT,
                                    pt.x * Self::PT_PER_UNIT,
                                    h_pt - pt.y * Self::PT_PER_UNIT,
                                );
                            }
                            PathSegment::Close => {
                                content.close_path();
                            }
                        }
                    }

                    if is_fill {
                        content.set_fill_rgb(r, g, b);
                        content.fill_nonzero();
                    } else {
                        content.set_stroke_rgb(r, g, b);
                        content.set_line_width(s.style.width * Self::PT_PER_UNIT);
                        content.set_line_cap(pdf_writer::types::LineCapStyle::RoundCap);
                        content.set_line_join(pdf_writer::types::LineJoinStyle::RoundJoin);
                        content.stroke();
                    }
                }
                content.restore_state();
            }

            let stream_bytes = content.finish();
            pdf.stream(content_id, &stream_bytes);

            let mut page = pdf.page(page_id);
            page.parent(page_tree_id);
            page.media_box(PdfRect::new(0.0, 0.0, w_pt, h_pt));
            page.contents(content_id);
            let mut resources = page.resources();
            let mut xobjs = resources.x_objects();
            for (name, r) in &xobjects {
                xobjs.pair(Name(name.as_bytes()), *r);
            }
            xobjs.finish();
            resources.finish();
            page.finish();

            stroke_painter.clear_cache();
        }

        pdf.catalog(catalog_id).pages(page_tree_id);
        pdf.pages(page_tree_id)
            .kids(page_ids.iter().copied())
            .count(page_ids.len() as i32);

        let bytes = pdf.finish();
        let mut f = File::create(out_path)?;
        f.write_all(&bytes)?;
        Ok(())
    }
}

fn pixmap_to_jpeg_bytes(pm: &Pixmap) -> Vec<u8> {
    let w = pm.width();
    let h = pm.height();
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    let src = pm.data();
    for i in (0..src.len()).step_by(4) {
        let a = src[i + 3] as u32;
        let inv = 255 - a;
        rgb.push((src[i] as u32 + inv).min(255) as u8);
        rgb.push((src[i + 1] as u32 + inv).min(255) as u8);
        rgb.push((src[i + 2] as u32 + inv).min(255) as u8);
    }
    let mut out = Vec::new();
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88);
    let _ = enc.encode(&rgb, w, h, image::ExtendedColorType::Rgb8);
    out
}
