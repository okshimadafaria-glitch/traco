use traco_core::doc::{DocumentLayout, PageSpec, PaperType};
use traco_core::doc_state::{DocPage, DocState};
use traco_core::model::{PenType, Stroke, StrokeStyle};
use traco_render::exporter::Exporter;
use traco_render::paper_painter::PaperPainter;
use traco_render::scene_renderer::{Camera, LiveOverlay, SceneRenderer};
use traco_render::stroke_painter::StrokePainter;

fn sample_stroke(id: i64, pen: PenType, dash: u8) -> Stroke {
    let mut style = StrokeStyle::new(pen, 0xFF1E3A8A, 8.0);
    style.dash = dash;
    Stroke::new(
        id,
        id,
        style,
        vec![50.0, 120.0, 200.0, 280.0],
        vec![80.0, 110.0, 90.0, 140.0],
        vec![0.3, 0.7, 0.9, 0.4],
        vec![0, 5, 10, 15],
        1000,
    )
}

#[test]
fn render_all_pens_and_paper_types() {
    let mut pm = tiny_skia::Pixmap::new(400, 560).unwrap();
    let paper = PaperPainter::new();
    for &pt in PaperType::ALL {
        for tone in 0..=3 {
            let mut pmut = pm.as_mut();
            paper.draw_screen(
                &mut pmut,
                PageSpec::new(2100.0, 2970.0, pt, -1),
                10.0,
                10.0,
                0.18,
                tone,
                true,
                true,
            );
        }
    }

    let mut painter = StrokePainter::new();
    let mut pmut = pm.as_mut();
    for (idx, &pen) in PenType::ALL.iter().enumerate() {
        let s = sample_stroke(idx as i64 + 1, pen, (idx % 3) as u8);
        painter.draw_committed(&mut pmut, tiny_skia::Transform::identity(), None, &s, idx as u64);
    }
}

#[test]
fn scene_renderer_and_pdf_png_export() {
    let spec = PageSpec::new(2100.0, 2970.0, PaperType::Cornell, -1);
    let layout = DocumentLayout::new(vec![spec], 70.0);
    let mut page = DocPage::new(0, "p0".into(), spec);
    let s1 = sample_stroke(1, PenType::Fountain, 0);
    let s2 = sample_stroke(2, PenType::Highlighter, 0);
    page.model.add(s1.clone()).unwrap();
    page.model.add(s2.clone()).unwrap();
    page.publish();
    let doc = DocState::new(layout, vec![page], None);

    let mut renderer = SceneRenderer::new();
    let mut target = tiny_skia::Pixmap::new(640, 480).unwrap();
    let cam = Camera {
        scale: 0.25,
        tx: 50.0,
        ty: 20.0,
        width: 640,
        height: 480,
    };
    renderer.draw_frame(&mut target, &doc, cam, false, None, &LiveOverlay::default(), None);

    let dir = std::env::temp_dir().join("traco_render_export_test");
    let _ = std::fs::create_dir_all(&dir);
    let png_path = dir.join("page.png");
    let pdf_path = dir.join("doc.pdf");

    let specs = [spec];
    let strokes = [vec![s1, s2]];
    let images = [vec![]];
    let exp = Exporter {
        specs: &specs,
        strokes: &strokes,
        images: &images,
        pdf_file: None,
        notebook_dir: None,
        paper_tone: 1,
    };
    exp.export_png(0, &png_path, 0.5).unwrap();
    exp.export_pdf(&pdf_path, 150.0).unwrap();

    let png_bytes = std::fs::read(&png_path).unwrap();
    assert_eq!(&png_bytes[..8], b"\x89PNG\r\n\x1a\n");
    let pdf_bytes = std::fs::read(&pdf_path).unwrap();
    assert!(pdf_bytes.starts_with(b"%PDF-"));

    let _ = std::fs::remove_dir_all(&dir);
}
