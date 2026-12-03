use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::Arc;

use traco_core::diag::{AppLogger, InputStats};
use traco_core::doc::{DocumentLayout, PageSize, PageSpec, PaperType};
use traco_core::doc_state::{DocHistory, InvalidationLog, PageEdit};
use traco_core::eraser::{EraseSession, Eraser, EraserMode};
use traco_core::geometry::{CurveSampler, Geo, SampleBuffer};
use traco_core::library::{default_app_logs_cache_dir, LibraryRepository, COVER_COLORS};
use traco_core::model::{PageImage, PageText, PenType, RectBox, Stroke, StrokeStyle};
use traco_core::page_model::{Edit, History, PageModel};
use traco_core::settings::{AppSettings, ClassroomTimer};
use traco_core::shapes::{ShapeFactory, ShapeKind, ShapeRecognizer};
use traco_core::store::{IoExecutor, PageCodec, PageStore};
use traco_core::stroke_builder::StrokeBuilder;

fn make_line_stroke(id: i64, x0: f32, y0: f32, x1: f32, y1: f32, n: usize) -> Stroke {
    let mut xs = Vec::with_capacity(n);
    let mut ys = Vec::with_capacity(n);
    let mut ps = Vec::with_capacity(n);
    let mut ts = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / (n - 1).max(1) as f32;
        xs.push(x0 + (x1 - x0) * t);
        ys.push(y0 + (y1 - y0) * t);
        ps.push(0.5);
        ts.push((i * 4) as i32);
    }
    Stroke::new(
        id,
        id,
        StrokeStyle::new(PenType::Ballpoint, 0xFF000000, 4.0),
        xs,
        ys,
        ps,
        ts,
        1000,
    )
}

#[test]
fn segment_distance() {
    assert_eq!(Geo::seg_seg_dist_sq(0.0, 0.0, 10.0, 10.0, 0.0, 10.0, 10.0, 0.0), 0.0);
    let d2 = Geo::seg_seg_dist_sq(0.0, 0.0, 10.0, 0.0, 0.0, 5.0, 10.0, 5.0);
    assert!((d2 - 25.0).abs() < 1e-4);
}

#[test]
fn sampler_passes_through_control_points() {
    let xs = [0.0, 10.0, 20.0, 30.0];
    let ys = [0.0, 15.0, 5.0, 20.0];
    let ws = [4.0, 4.0, 4.0, 4.0];
    let mut out = SampleBuffer::with_capacity(64);
    CurveSampler::sample(&xs, &ys, &ws, 4, 2.0, &mut out, 0);
    assert!(out.len() > 4);
    assert!((out.xs[0] - 0.0).abs() < 1e-4 && (out.ys[0] - 0.0).abs() < 1e-4);
    assert!((out.xs[out.len() - 1] - 30.0).abs() < 1e-4);
    assert!((out.ys[out.len() - 1] - 20.0).abs() < 1e-4);
}

#[test]
fn builder_ends_at_pen_lift() {
    let style = StrokeStyle::new(PenType::Ballpoint, 0xFF000000, 5.0);
    let mut b = StrokeBuilder::new(style, 0.35, 1000, 1.0);
    for i in 0..10 {
        b.add(i as f32 * 5.0, i as f32 * 2.0, 0.6, 1000 + i * 8);
    }
    let s = b.finish(1, 1).expect("stroke");
    assert!((s.xs[s.len() - 1] - 45.0).abs() < 1e-3);
    assert!((s.ys[s.len() - 1] - 18.0).abs() < 1e-3);
}

#[test]
fn builder_drops_capacitive_lift_off_hook() {
    let style = StrokeStyle::new(PenType::Ballpoint, 0xFF000000, 5.0);
    let mut b = StrokeBuilder::new(style, 0.35, 1000, 1.0);
    for i in 0..10 {
        b.add(i as f32 * 5.0, 0.0, 0.5, 1000 + i * 8);
    }
    let last_x = b.xs[b.count() - 1];
    // Retrocesso curto ao levantar a ponta (retido em last_raw e descartado por finish())
    b.add(last_x - 0.3, 0.0, 0.2, 1082);
    let s = b.finish(1, 1).expect("stroke");
    assert!(s.xs[s.len() - 1] >= last_x - 0.01);
}

#[test]
fn stroke_eraser_removes_touched_stroke_only() {
    let mut page = PageModel::new();
    let s1 = make_line_stroke(1, 0.0, 0.0, 100.0, 0.0, 10);
    let s2 = make_line_stroke(2, 0.0, 200.0, 100.0, 200.0, 10);
    page.add(s1).unwrap();
    page.add(s2).unwrap();

    let mut session = EraseSession::new(EraserMode::Stroke, 15.0);
    let dirty = session.erase(&mut page, 50.0, -20.0, 50.0, 20.0, |_| {});
    assert!(dirty.is_some());
    assert_eq!(page.stroke_count(), 1);
    assert!(page.get(1).is_none());
    assert!(page.get(2).is_some());
}

#[test]
fn precision_eraser_splits_in_two() {
    let s = make_line_stroke(1, 0.0, 0.0, 200.0, 0.0, 21);
    let mut next_id = 10_i64;
    let parts = Eraser::split(&s, 100.0, -5.0, 100.0, 5.0, 15.0, || {
        next_id += 1;
        next_id
    })
    .expect("should split");
    assert_eq!(parts.len(), 2);
    let gap = parts[1].xs[0] - parts[0].xs[parts[0].len() - 1];
    assert!(gap > 15.0);

    let miss = Eraser::split(&s, 100.0, 100.0, 100.0, 120.0, 10.0, || 99);
    assert!(miss.is_none());
}

#[test]
fn erase_then_undo_restores_and_revert() {
    let mut page = PageModel::new();
    let s = make_line_stroke(1, 0.0, 0.0, 200.0, 0.0, 21);
    page.add(s).unwrap();
    let mut hist = History::default();

    let mut session = EraseSession::new(EraserMode::Precision, 15.0);
    session.erase(&mut page, 100.0, 0.0, 100.0, 0.0, |_| {});
    assert_eq!(page.stroke_count(), 2);
    hist.push(session.to_edit());

    let inv = hist.undo().unwrap();
    page.apply(&inv);
    assert_eq!(page.stroke_count(), 1);
    assert!(page.get(1).is_some());

    // Revert leaves page untouched
    let mut s2 = EraseSession::new(EraserMode::Precision, 15.0);
    s2.erase(&mut page, 80.0, 0.0, 80.0, 0.0, |_| {});
    s2.erase(&mut page, 120.0, 0.0, 120.0, 0.0, |_| {});
    s2.revert(&mut page);
    assert_eq!(page.stroke_count(), 1);
    assert!(page.get(1).is_some());
}

#[test]
fn spatial_query_1000_strokes() {
    let mut page = PageModel::new();
    for i in 0..1000 {
        let y = (i as f32) * 10.0;
        let s = make_line_stroke(i + 1, 0.0, y, 50.0, y, 4);
        page.add(s).unwrap();
    }
    let found = page.query(RectBox::new(0.0, 100.0, 50.0, 150.0));
    assert!(found.len() >= 5 && found.len() <= 10);
}

#[test]
fn codec_round_trip_v3_and_images() {
    let mut style = StrokeStyle::new(PenType::Fountain, 0xFF1E3A8A, 9.0);
    style.dash = 1;
    style.tip_sharpness = 0.72;
    style.tip_flatness = 0.65;
    let s = Stroke::new(
        42,
        10,
        style,
        vec![1.0, 2.0, 3.0],
        vec![4.0, 5.0, 6.0],
        vec![0.3, 0.6, 0.9],
        vec![0, 5, 10],
        123456789,
    );
    let img = PageImage {
        id: 77,
        z: 5,
        file_name: "img_1.png".to_string(),
        x: 100.0,
        y: 200.0,
        width: 300.0,
        height: 400.0,
        rotation_deg: 45.0,
        alpha: 0.9,
        created_at: 987654,
    };
    let mut buf = Vec::new();
    PageCodec::write(&mut buf, &[s.clone()], &[img.clone()]).unwrap();
    let decoded = PageCodec::read_content(&buf[..]).unwrap();
    assert_eq!(decoded.strokes.len(), 1);
    assert_eq!(decoded.images.len(), 1);
    assert_eq!(decoded.strokes[0].id, 42);
    assert_eq!(decoded.strokes[0].style.dash, 1);
    assert!((decoded.strokes[0].style.tip_sharpness - 0.72).abs() < 1e-5);
    assert!((decoded.strokes[0].style.tip_flatness - 0.65).abs() < 1e-5);
    assert_eq!(decoded.images[0], img);
}

#[test]
fn journal_recovers_after_crash_and_ignores_torn_tail() {
    let dir = tempfile::tempdir().unwrap();
    let io = IoExecutor::new("test-io");
    let store = PageStore::new(dir.path(), "page1", io.clone());
    let s1 = make_line_stroke(1, 0.0, 0.0, 50.0, 50.0, 5);
    let s2 = make_line_stroke(2, 10.0, 10.0, 60.0, 60.0, 5);
    store.save_snapshot_sync(&[s1], &[]).unwrap();
    store.record(Edit::new(vec![], vec![s2]));
    io.flush();

    // Corrompe a cauda do journal
    let jpath = dir.path().join("page1.journal");
    let mut f = OpenOptions::new().append(true).open(&jpath).unwrap();
    f.write_all(&[0xDE, 0xAD, 0xBE, 0xEF, 0x12, 0x34]).unwrap();

    let loaded = store.load_content().unwrap();
    assert_eq!(loaded.strokes.len(), 2);
    assert!(!dir.path().join("page1.ink.tmp").exists());
}

#[test]
fn doc_layout_invalidation_and_history() {
    let layout = DocumentLayout::new(
        vec![
            PageSpec::new(2100.0, 2970.0, PaperType::Lined, -1),
            PageSpec::new(2100.0, 2970.0, PaperType::Grid, -1),
        ],
        70.0,
    );
    assert_eq!(layout.page_at(100.0, 100.0), Some(0));
    assert_eq!(layout.page_at(100.0, 20.0), None); // no gap inicial
    assert_eq!(layout.nearest_page(3100.0), Some(1));
    assert_eq!(
        layout.pages_in(RectBox::new(0.0, 100.0, 2100.0, 3200.0)),
        Some(0..=1)
    );

    let mut log = InvalidationLog::new(4);
    log.add(2, RectBox::new(0.0, 0.0, 100.0, 100.0));
    assert!(log.is_stale(RectBox::new(50.0, 50.0, 60.0, 60.0), 1));
    assert!(!log.is_stale(RectBox::new(200.0, 200.0, 250.0, 250.0), 1));

    let mut dh = DocHistory::default();
    let s1 = make_line_stroke(1, 0.0, 0.0, 10.0, 10.0, 3);
    let s2 = make_line_stroke(2, 0.0, 0.0, 10.0, 10.0, 3);
    dh.push(vec![
        PageEdit::new(0, Edit::new(vec![], vec![s1])),
        PageEdit::new(1, Edit::new(vec![], vec![s2])),
    ]);
    let inv = dh.undo().unwrap();
    assert_eq!(inv.len(), 2);
    assert_eq!(inv[0].page, 1);
    assert_eq!(inv[0].edit.removed.len(), 1);
}

#[test]
fn shapes_gallery_and_recognizer() {
    assert_eq!(ShapeKind::ALL.len(), 53);
    for &kind in ShapeKind::ALL {
        let polys = ShapeFactory::build(kind, 10.0, 20.0, 210.0, 180.0);
        assert!(!polys.is_empty(), "Shape {:?} produced empty polylines", kind);
        for poly in polys {
            assert!(poly.len() >= 4, "Shape {:?} produced short polyline", kind);
        }
    }

    // Linha reta
    let xs: Vec<f32> = (0..20).map(|i| 10.0 + i as f32 * 10.0).collect();
    let ys: Vec<f32> = (0..20).map(|i| 50.0 + (i % 2) as f32 * 0.5).collect();
    assert!(ShapeRecognizer::recognize(&xs, &ys, 20).is_some());

    // Círculo
    let mut cxs = Vec::new();
    let mut cys = Vec::new();
    for i in 0..=40 {
        let a = std::f32::consts::TAU * i as f32 / 40.0;
        cxs.push(200.0 + 80.0 * a.cos());
        cys.push(200.0 + 80.0 * a.sin());
    }
    assert!(ShapeRecognizer::recognize(&cxs, &cys, cxs.len()).is_some());
}

#[test]
fn library_settings_and_timer() {
    let dir = tempfile::tempdir().unwrap();
    let mut repo = LibraryRepository::open(dir.path().join("library"));
    let nb = repo.create(
        "Cálculo I",
        COVER_COLORS[1],
        PaperType::Grid,
        PageSize::A4,
        "Matemática",
        false,
        3,
        1,
    );
    assert_eq!(nb.pages.len(), 3);
    assert_eq!(repo.folders, vec!["Matemática"]);
    repo.rename_folder("Matemática", "Cálculo");
    assert_eq!(repo.folders, vec!["Cálculo"]);
    assert_eq!(repo.get(&nb.id).unwrap().folder, "Cálculo");
    let dup = repo.duplicate(&nb.id).unwrap();
    assert!(dup.title.contains("(cópia)"));
    repo.trash(&dup.id);
    assert!(repo.get(&dup.id).unwrap().trashed_at.is_some());
    repo.restore(&dup.id);
    assert!(repo.get(&dup.id).unwrap().trashed_at.is_none());

    let settings_path = dir.path().join("settings.json");
    let mut s = AppSettings::load_from(settings_path.clone());
    s.set_pen_color(PenType::Fountain, 0xFFD92D20);
    s.save().unwrap();
    let s2 = AppSettings::load_from(settings_path);
    assert_eq!(s2.pen_cal(PenType::Fountain).color, 0xFFD92D20);

    let mut timer = ClassroomTimer::default();
    timer.set_preset_minutes(1);
    timer.toggle(0);
    assert!(!timer.tick(30_000));
    assert_eq!(timer.display_seconds(), 30);
    assert!(timer.tick(61_000));
    assert!(timer.is_finished());
    assert_eq!(timer.finish_count, 1);
}

#[test]
fn custom_logs_cache_dir_settings_and_logger() {
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.json");
    let custom_a = dir.path().join("storage_a");
    let custom_b = dir.path().join("storage_b");

    let mut s = AppSettings::load_from(settings_path.clone());
    assert!(!s.has_custom_logs_cache_dir());
    assert_eq!(s.resolved_logs_cache_dir(), default_app_logs_cache_dir());

    s.set_logs_cache_dir(Some(custom_a.clone()));
    assert!(s.has_custom_logs_cache_dir());
    assert_eq!(s.resolved_logs_cache_dir(), custom_a);
    assert_eq!(s.logs_dir(), custom_a.join("logs"));
    assert_eq!(s.cache_dir(), custom_a.join("cache"));
    s.save().unwrap();

    let mut reloaded = AppSettings::load_from(settings_path);
    assert!(reloaded.has_custom_logs_cache_dir());
    assert_eq!(reloaded.resolved_logs_cache_dir(), custom_a);

    let logger = Arc::new(AppLogger::new(reloaded.resolved_logs_cache_dir()));
    assert!(custom_a.join("logs").is_dir());
    assert!(custom_a.join("cache").is_dir());

    let stats = InputStats::new();
    stats.attach_logger(logger.clone());
    stats.report_error("pdf", "falha simulada");

    let log_a = fs::read_to_string(logger.log_file_path()).unwrap();
    assert!(log_a.contains("[ERROR] pdf: falha simulada"));

    fs::write(logger.cache_dir().join("tile_0.bin"), b"1234").unwrap();
    assert_eq!(logger.clear_cache().unwrap(), 1);
    assert!(!logger.cache_dir().join("tile_0.bin").exists());

    logger.set_base_dir(custom_b.clone()).unwrap();
    assert_eq!(logger.base_dir(), custom_b);
    assert!(custom_b.join("logs").is_dir());
    assert!(custom_b.join("cache").is_dir());
    let log_b = fs::read_to_string(logger.log_file_path()).unwrap();
    assert!(log_b.contains("Pasta de logs e cache alterada"));

    reloaded.set_logs_cache_dir(None);
    assert!(!reloaded.has_custom_logs_cache_dir());
    assert_eq!(reloaded.resolved_logs_cache_dir(), default_app_logs_cache_dir());
}

#[test]
fn page_text_codec_journal_and_undo() {
    let dir = tempfile::tempdir().unwrap();
    let io = IoExecutor::new("test-text-io");
    let store = PageStore::new(dir.path(), "page_txt", io.clone());
    let txt = PageText {
        id: 1,
        z: 1,
        text: "Anotação de teste\nLinha 2".to_string(),
        x: 120.0,
        y: 240.0,
        width: 480.0,
        font_size: 34.0,
        color: 0xFF1F2329,
        created_at: 42_000,
    };
    let mut page = PageModel::new();
    let mut hist = History::default();
    let edit = Edit::with_texts(vec![], vec![txt.clone()]);
    page.apply(&edit);
    hist.push(edit.clone());
    assert_eq!(page.text_count(), 1);
    assert!(page.top_text_at(150.0, 260.0, 10.0).is_some());

    store.record(edit);
    io.flush();
    let loaded = store.load_content().unwrap();
    assert_eq!(loaded.texts.len(), 1);
    assert_eq!(loaded.texts[0].text, "Anotação de teste\nLinha 2");

    store.save_snapshot_with_texts(vec![], vec![], vec![txt.clone()]);
    io.flush();
    let loaded2 = store.load_content().unwrap();
    assert_eq!(loaded2.texts, vec![txt]);

    let inv = hist.undo().unwrap();
    page.apply(&inv);
    assert_eq!(page.text_count(), 0);
}

#[test]
fn stabilization_smooths_jittery_stroke() {
    let style = StrokeStyle::new(PenType::Fountain, 0xFF1E3A8A, 6.0);
    let mut raw = StrokeBuilder::new(style, 0.0, 1000, 1.0);
    let mut smooth = StrokeBuilder::new(style, 1.0, 1000, 1.0);
    for i in 0..40 {
        let x = i as f32 * 8.0;
        let jitter = if i % 2 == 0 { 6.0 } else { -6.0 };
        let y = 100.0 + jitter;
        raw.add(x, y, 0.6, 1000 + i * 8);
        smooth.add(x, y, 0.6, 1000 + i * 8);
    }
    let s_raw = raw.finish(1, 1).unwrap();
    let s_smooth = smooth.finish(2, 2).unwrap();
    let dev = |s: &Stroke| -> f32 {
        s.ys[2..s.len() - 2]
            .iter()
            .map(|y| (y - 100.0).abs())
            .sum::<f32>()
            / (s.len() - 4).max(1) as f32
    };
    assert!(
        dev(&s_smooth) < dev(&s_raw) * 0.4,
        "expected strong stabilization: smooth={} vs raw={}",
        dev(&s_smooth),
        dev(&s_raw)
    );
}
