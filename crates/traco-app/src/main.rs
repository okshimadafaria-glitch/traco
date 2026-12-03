mod canvas;
mod components;
mod editor_ui;
mod icons;
mod library_ui;
mod settings_ui;
mod theme;
mod viewport;

use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use traco_core::diag::{AppLogger, InputStats};
use traco_core::library::LibraryRepository;
use traco_core::settings::AppSettings;
use traco_core::store::IoExecutor;

use crate::canvas::CanvasController;
use crate::components::play_timer_beep;
use crate::editor_ui::{show_editor_screen, EditorAction, EditorUiState};
use crate::library_ui::{show_library_screen, LibraryAction, LibraryUiState};
use crate::settings_ui::{show_settings_dialog, SettingsUiState};
use crate::theme::{apply_egui_theme, install_fonts, resolve_dark, Palette};

struct TracoApp {
    repo: LibraryRepository,
    settings: AppSettings,
    logger: Arc<AppLogger>,
    canvas: CanvasController,
    library_ui: LibraryUiState,
    editor_ui: EditorUiState,
    settings_ui: SettingsUiState,
    open_notebook_id: Option<String>,
    show_settings: bool,
    boot_instant: Instant,
    last_dark: Option<bool>,
}

impl TracoApp {
    fn new() -> Self {
        let io = IoExecutor::new("traco-io");
        let settings = AppSettings::load_default();
        let logger = Arc::new(AppLogger::new(settings.resolved_logs_cache_dir()));
        logger.log(
            "INFO",
            &format!(
                "Traço iniciado (logs/cache: {})",
                logger.base_dir().display()
            ),
        );
        let stats = Arc::new(InputStats::new());
        stats.attach_logger(logger.clone());
        Self {
            repo: LibraryRepository::open_default(),
            settings,
            logger,
            canvas: CanvasController::new(io, stats),
            library_ui: LibraryUiState::default(),
            editor_ui: EditorUiState::default(),
            settings_ui: SettingsUiState::default(),
            open_notebook_id: None,
            show_settings: false,
            boot_instant: Instant::now(),
            last_dark: None,
        }
    }

    fn open_notebook(&mut self, id: String, scroll_page: Option<usize>, ctx: &egui::Context) {
        if let Some(nb) = self.repo.get(&id).cloned() {
            let dir = self.repo.dir_of(&nb.id);
            let pdf = self.repo.pdf_of(&nb);
            let page = scroll_page.unwrap_or(nb.last_page);
            self.logger.log(
                "INFO",
                &format!("Caderno aberto: {} ({})", nb.title, nb.id),
            );
            self.canvas.open_notebook(&nb, dir, pdf, page, ctx);
            self.open_notebook_id = Some(id);
            self.editor_ui.popover = editor_ui::ActivePopover::None;
        }
    }
}

impl eframe::App for TracoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dark = resolve_dark(self.settings.theme, ctx);
        let pal = Palette::for_dark(dark);
        if self.last_dark != Some(dark) {
            apply_egui_theme(ctx, &pal);
            self.last_dark = Some(dark);
        }

        // TimerTicker (a cada 250ms quando rodando)
        let now_ms = self.boot_instant.elapsed().as_millis() as u64;
        if self.settings.timer.running {
            if self.settings.timer.tick(now_ms) && self.settings.timer.beep_on_finish {
                play_timer_beep();
            }
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        if let Some(nb_id) = self.open_notebook_id.clone() {
            if let Some(nb) = self.repo.get(&nb_id).cloned() {
                match show_editor_screen(
                    ctx,
                    &nb,
                    &mut self.repo,
                    &mut self.settings,
                    &mut self.canvas,
                    &mut self.editor_ui,
                    &pal,
                    now_ms,
                ) {
                    EditorAction::None => {}
                    EditorAction::CloseToLibrary => {
                        self.canvas.close_document();
                        self.open_notebook_id = None;
                    }
                    EditorAction::OpenSettings => {
                        self.show_settings = true;
                    }
                    EditorAction::ReloadNotebook(target_page) => {
                        self.open_notebook(nb_id, Some(target_page), ctx);
                    }
                }
            } else {
                self.open_notebook_id = None;
            }
        } else {
            match show_library_screen(
                ctx,
                &mut self.library_ui,
                &mut self.repo,
                &self.settings,
                &pal,
            ) {
                LibraryAction::None => {}
                LibraryAction::OpenNotebook(id) => {
                    self.open_notebook(id, None, ctx);
                }
                LibraryAction::OpenSettings => {
                    self.show_settings = true;
                }
            }
        }

        show_settings_dialog(
            ctx,
            &mut self.show_settings,
            &mut self.settings,
            &mut self.settings_ui,
            &self.logger,
            &pal,
            now_ms,
        );
    }

    fn on_exit(&mut self) {
        if let Some(id) = &self.open_notebook_id {
            self.repo.set_last_page(id, self.canvas.current_page);
        }
        self.canvas.save_now();
        self.canvas.io.flush();
        let _ = self.settings.save();
        self.logger.log("INFO", "Traço encerrado");
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Traço")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([720.0, 500.0]),
        renderer: eframe::Renderer::Wgpu,
        multisampling: 4,
        ..Default::default()
    };

    eframe::run_native(
        "Traço",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(TracoApp::new()))
        }),
    )
}
