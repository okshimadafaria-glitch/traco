use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use traco_core::doc::{PageSize, PaperType};
use traco_core::library::{LibraryRepository, Notebook, SortOrder, COVER_COLORS};
use traco_core::settings::AppSettings;
use traco_render::paper_painter::PaperPainter;
use traco_render::pdf_source::PdfSource;

use crate::components::{draw_brand_logo, draw_paper_thumb};
use crate::icons::{icon_button, inline_icon, paint_icon, Icon};
use crate::theme::{argb_opaque_egui, Palette};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavSection {
    All,
    Recents,
    Favorites,
    Pdfs,
    Trash,
    Folder(String),
}

impl NavSection {
    pub fn title(&self) -> String {
        match self {
            Self::All => "Documentos".into(),
            Self::Recents => "Recentes".into(),
            Self::Favorites => "Favoritos".into(),
            Self::Pdfs => "PDFs Importados".into(),
            Self::Trash => "Lixeira".into(),
            Self::Folder(f) => f.clone(),
        }
    }
}

pub struct LibraryUiState {
    pub section: NavSection,
    pub query: String,
    pub sort: SortOrder,
    pub status_banner: Option<String>,
    // Diálogo Novo Caderno
    pub show_new_dialog: bool,
    pub new_title: String,
    pub new_folder: String,
    pub new_color: u32,
    pub new_size: PageSize,
    pub new_paper: PaperType,
    pub new_paper_cat: String,
    pub new_landscape: bool,
    pub new_pages: usize,
    pub new_tone: i32,
    // Diálogos auxiliares
    pub show_folder_dialog: bool,
    pub folder_input: String,
    pub rename_target: Option<(String, String)>,
    pub move_target: Option<(String, String)>,
}

impl Default for LibraryUiState {
    fn default() -> Self {
        Self {
            section: NavSection::All,
            query: String::new(),
            sort: SortOrder::Modified,
            status_banner: None,
            show_new_dialog: false,
            new_title: String::new(),
            new_folder: String::new(),
            new_color: COVER_COLORS[1],
            new_size: PageSize::A4,
            new_paper: PaperType::Lined,
            new_paper_cat: "Todas".into(),
            new_landscape: false,
            new_pages: 5,
            new_tone: 1,
            show_folder_dialog: false,
            folder_input: String::new(),
            rename_target: None,
            move_target: None,
        }
    }
}

pub enum LibraryAction {
    None,
    OpenNotebook(String),
    OpenSettings,
}

pub fn show_library_screen(
    ctx: &egui::Context,
    state: &mut LibraryUiState,
    repo: &mut LibraryRepository,
    settings: &AppSettings,
    pal: &Palette,
) -> LibraryAction {
    let mut action = LibraryAction::None;

    // Atalho PC: Ctrl+N abre Novo Caderno
    if !ctx.wants_keyboard_input()
        && ctx.input(|i| (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::N))
    {
        open_new_dialog(state, settings);
    }

    let active_notebooks: Vec<&Notebook> = repo
        .notebooks
        .iter()
        .filter(|n| n.trashed_at.is_none())
        .collect();
    let active_count = active_notebooks.len();
    let total_pages: usize = active_notebooks.iter().map(|n| n.pages.len()).sum();
    let fav_count = active_notebooks.iter().filter(|n| n.favorite).count();
    let pdf_count = active_notebooks.iter().filter(|n| n.pdf_file.is_some()).count();
    let trash_count = repo.notebooks.iter().filter(|n| n.trashed_at.is_some()).count();

    let screen_w = ctx.screen_rect().width();
    let wide = screen_w >= 720.0;

    // Sidebar fixa em telas >= 720px
    if wide {
        egui::SidePanel::left("library_sidebar")
            .exact_width(236.0)
            .frame(
                egui::Frame::NONE
                    .fill(pal.surface)
                    .inner_margin(egui::Margin::symmetric(14, 16))
                    .stroke(Stroke::new(1.0_f32, pal.outline_variant)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    draw_brand_logo(ui, 34.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Traço").strong().size(18.0));
                        ui.label(
                            RichText::new(format!("{active_count} cadernos · {total_pages} pág."))
                                .size(11.0)
                                .color(pal.on_surface_variant),
                        );
                    });
                });
                ui.add_space(16.0);

                sidebar_item(ui, &mut state.section, NavSection::All, Icon::Library, "Documentos", Some(active_count), pal);
                sidebar_item(ui, &mut state.section, NavSection::Recents, Icon::Timer, "Recentes", None, pal);
                sidebar_item(ui, &mut state.section, NavSection::Favorites, Icon::Star, "Favoritos", Some(fav_count), pal);
                sidebar_item(ui, &mut state.section, NavSection::Pdfs, Icon::Pdf, "PDFs Importados", Some(pdf_count), pal);
                sidebar_item(ui, &mut state.section, NavSection::Trash, Icon::Trash, "Lixeira", Some(trash_count), pal);

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("PASTAS E DISCIPLINAS")
                            .size(10.5)
                            .strong()
                            .color(pal.on_surface_variant),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(RichText::new("+ Nova").size(11.0).color(pal.primary))
                            .clicked()
                        {
                            state.folder_input.clear();
                            state.show_folder_dialog = true;
                        }
                    });
                });
                ui.add_space(4.0);

                if repo.folders.is_empty() {
                    ui.label(
                        RichText::new("Crie pastas para separar aulas, matérias ou projetos.")
                            .size(11.5)
                            .color(pal.on_surface_variant),
                    );
                } else {
                    let folders_clone = repo.folders.clone();
                    let mut remove_folder: Option<String> = None;
                    for f in folders_clone {
                        let count = repo
                            .notebooks
                            .iter()
                            .filter(|n| n.trashed_at.is_none() && n.folder == f)
                            .count();
                        ui.horizontal(|ui| {
                            let selected = state.section == NavSection::Folder(f.clone());
                            if ui
                                .selectable_label(selected, format!("● {f} ({count})"))
                                .clicked()
                            {
                                state.section = NavSection::Folder(f.clone());
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("×").clicked() {
                                        remove_folder = Some(f.clone());
                                    }
                                },
                            );
                        });
                    }
                    if let Some(rm) = remove_folder {
                        if state.section == NavSection::Folder(rm.clone()) {
                            state.section = NavSection::All;
                        }
                        repo.remove_folder(&rm);
                    }
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    let btn = egui::Frame::NONE
                        .fill(pal.surface_variant)
                        .corner_radius(10.0)
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                inline_icon(ui, Icon::Settings, 16.0, pal.on_surface);
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Configurações").strong().size(13.0));
                                    ui.label(
                                        RichText::new("Caneta, palma e cronômetro")
                                            .size(11.0)
                                            .color(pal.on_surface_variant),
                                    );
                                });
                            });
                        })
                        .response
                        .interact(Sense::click());
                    if btn.clicked() {
                        action = LibraryAction::OpenSettings;
                    }
                });
            });
    }

    // Painel Principal
    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(pal.background)
                .inner_margin(egui::Margin::symmetric(if wide { 28 } else { 18 }, 20)),
        )
        .show(ctx, |ui| {
            // Chips compactos se janela estreita
            if !wide {
                ui.horizontal_wrapped(|ui| {
                    for (sec, lbl) in [
                        (NavSection::All, "Documentos"),
                        (NavSection::Recents, "Recentes"),
                        (NavSection::Favorites, "Favoritos"),
                        (NavSection::Pdfs, "PDFs"),
                        (NavSection::Trash, "Lixeira"),
                    ] {
                        if ui.selectable_label(state.section == sec, lbl).clicked() {
                            state.section = sec;
                        }
                    }
                    if icon_button(
                        ui,
                        Icon::Settings,
                        "Configurações",
                        Vec2::splat(28.0),
                        pal.surface_variant,
                        pal.on_surface,
                        8.0,
                    )
                    .clicked()
                    {
                        action = LibraryAction::OpenSettings;
                    }
                });
                ui.add_space(8.0);
            }

            // Filtra e ordena cadernos visíveis
            let mut visible: Vec<Notebook> = match &state.section {
                NavSection::All => repo
                    .notebooks
                    .iter()
                    .filter(|n| n.trashed_at.is_none())
                    .cloned()
                    .collect(),
                NavSection::Recents => {
                    let mut list: Vec<Notebook> = repo
                        .notebooks
                        .iter()
                        .filter(|n| n.trashed_at.is_none())
                        .cloned()
                        .collect();
                    list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
                    list.truncate(12);
                    list
                }
                NavSection::Favorites => repo
                    .notebooks
                    .iter()
                    .filter(|n| n.trashed_at.is_none() && n.favorite)
                    .cloned()
                    .collect(),
                NavSection::Pdfs => repo
                    .notebooks
                    .iter()
                    .filter(|n| n.trashed_at.is_none() && n.pdf_file.is_some())
                    .cloned()
                    .collect(),
                NavSection::Trash => repo
                    .notebooks
                    .iter()
                    .filter(|n| n.trashed_at.is_some())
                    .cloned()
                    .collect(),
                NavSection::Folder(f) => repo
                    .notebooks
                    .iter()
                    .filter(|n| n.trashed_at.is_none() && &n.folder == f)
                    .cloned()
                    .collect(),
            };

            let q = state.query.trim().to_lowercase();
            if !q.is_empty() {
                visible.retain(|n| {
                    n.title.to_lowercase().contains(&q) || n.folder.to_lowercase().contains(&q)
                });
            }

            match state.sort {
                SortOrder::Modified => visible.sort_by(|a, b| b.updated_at.cmp(&a.updated_at)),
                SortOrder::Created => visible.sort_by(|a, b| b.created_at.cmp(&a.created_at)),
                SortOrder::Name => visible.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
            }

            // Cabeçalho
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(state.section.title()).size(24.0).strong());
                    let item_word = if visible.len() == 1 { "item" } else { "itens" };
                    ui.label(
                        RichText::new(format!(
                            "{} {item_word} · {total_pages} páginas no acervo",
                            visible.len()
                        ))
                        .size(12.5)
                        .color(pal.on_surface_variant),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("sort_combo")
                        .selected_text(format!("Ordenar: {}", state.sort.label()))
                        .show_ui(ui, |ui| {
                            for &o in SortOrder::ALL {
                                ui.selectable_value(
                                    &mut state.sort,
                                    o,
                                    format!("Ordenar por {}", o.label().to_lowercase()),
                                );
                            }
                        });
                    ui.add_space(8.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut state.query)
                            .desired_width(if wide { 240.0 } else { 160.0 })
                            .hint_text("Buscar caderno ou pasta…"),
                    );
                    inline_icon(ui, Icon::Search, 15.0, pal.on_surface_variant);
                });
            });

            if let Some(banner) = &state.status_banner {
                ui.add_space(8.0);
                egui::Frame::NONE
                    .fill(pal.primary_container)
                    .corner_radius(8.0)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(banner).color(pal.on_primary_container),
                        );
                    });
            }

            // Banner da Lixeira
            if state.section == NavSection::Trash && !visible.is_empty() {
                ui.add_space(10.0);
                egui::Frame::NONE
                    .fill(pal.surface_variant)
                    .corner_radius(10.0)
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Itens na lixeira são removidos definitivamente após 30 dias.");
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.button("Esvaziar lixeira").clicked() {
                                        repo.empty_trash();
                                    }
                                },
                            );
                        });
                    });
            }

            ui.add_space(16.0);

            egui::ScrollArea::vertical().show(ui, |ui| {
                let current_folder = match &state.section {
                    NavSection::Folder(f) => f.clone(),
                    _ => String::new(),
                };

                // QuickActionStrip (5 cartões)
                if state.section != NavSection::Trash && state.query.trim().is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        if quick_action_card(
                            ui,
                            Icon::QuickNote,
                            "Nota Rápida",
                            "Abrir folha A4 em 1 toque",
                            pal.primary,
                            pal.on_primary,
                        ) {
                            let num = active_count + 1;
                            let nb = repo.create(
                                &format!("Nota rápida {num}"),
                                COVER_COLORS[0],
                                PaperType::Lined,
                                PageSize::A4,
                                &current_folder,
                                false,
                                1,
                                settings.paper_tone,
                            );
                            action = LibraryAction::OpenNotebook(nb.id);
                        }
                        if quick_action_card(
                            ui,
                            Icon::AddPage,
                            "Novo Caderno",
                            "Capa, pauta e tamanho",
                            pal.surface,
                            pal.on_surface,
                        ) {
                            open_new_dialog(state, settings);
                            state.new_folder = current_folder.clone();
                        }
                        if quick_action_card(
                            ui,
                            Icon::Pdf,
                            "Importar PDF",
                            "Apostilas, slides e livros",
                            pal.surface,
                            pal.on_surface,
                        ) {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("PDF", &["pdf"])
                                .pick_file()
                            {
                                match PdfSource::page_sizes_from_file(&path) {
                                    Ok(sizes) => {
                                        let title = path
                                            .file_stem()
                                            .and_then(|s| s.to_str())
                                            .unwrap_or("PDF importado");
                                        match repo.import_pdf_with_sizes(
                                            &path,
                                            title,
                                            COVER_COLORS[0],
                                            &current_folder,
                                            &sizes,
                                        ) {
                                            Ok(nb) => {
                                                state.status_banner = None;
                                                action = LibraryAction::OpenNotebook(nb.id);
                                            }
                                            Err(e) => {
                                                state.status_banner =
                                                    Some(format!("Não foi possível importar: {e}"));
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        state.status_banner =
                                            Some(format!("Não foi possível importar: {e}"));
                                    }
                                }
                            }
                        }
                        if quick_action_card(
                            ui,
                            Icon::Folder,
                            "Nova Pasta",
                            "Organizar disciplinas",
                            pal.surface,
                            pal.on_surface,
                        ) {
                            state.folder_input.clear();
                            state.show_folder_dialog = true;
                        }
                        if quick_action_card(
                            ui,
                            Icon::Timer,
                            "Cronômetro",
                            "Dinâmicas de aula",
                            pal.surface,
                            pal.on_surface,
                        ) {
                            action = LibraryAction::OpenSettings;
                        }
                    });
                    ui.add_space(18.0);
                }

                // Continuar de onde parou (top 3 em All)
                if state.section == NavSection::All && state.query.trim().is_empty() && !visible.is_empty() {
                    let mut recent3: Vec<&Notebook> = repo
                        .notebooks
                        .iter()
                        .filter(|n| n.trashed_at.is_none())
                        .collect();
                    recent3.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
                    recent3.truncate(3);

                    ui.label(RichText::new("Continuar de onde parou").strong().size(15.0));
                    ui.add_space(8.0);
                    let mut open_id: Option<String> = None;
                    ui.horizontal_wrapped(|ui| {
                        for nb in recent3 {
                            let resp = egui::Frame::NONE
                                .fill(pal.surface)
                                .stroke(Stroke::new(1.0_f32, pal.outline_variant))
                                .corner_radius(14.0)
                                .inner_margin(10.0)
                                .show(ui, |ui| {
                                    ui.set_width(250.0);
                                    ui.horizontal(|ui| {
                                        let (cr, _) = ui.allocate_exact_size(Vec2::new(40.0, 52.0), Sense::hover());
                                        ui.painter().rect_filled(cr, 4.0, argb_opaque_egui(nb.color));
                                        ui.painter().rect_filled(
                                            Rect::from_min_size(cr.min, Vec2::new(6.0, cr.height())),
                                            2.0,
                                            Color32::from_black_alpha(45),
                                        );
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(&nb.title).strong().size(13.5));
                                            let folder_part = if nb.folder.is_empty() {
                                                String::new()
                                            } else {
                                                format!(" · {}", nb.folder)
                                            };
                                            ui.label(
                                                RichText::new(format!(
                                                    "Pág. {} de {}{}",
                                                    nb.last_page + 1,
                                                    nb.pages.len().max(1),
                                                    folder_part
                                                ))
                                                .size(11.5)
                                                .color(pal.on_surface_variant),
                                            );
                                        });
                                    });
                                })
                                .response
                                .interact(Sense::click());
                            if resp.clicked() {
                                open_id = Some(nb.id.clone());
                            }
                        }
                    });
                    if let Some(id) = open_id {
                        action = LibraryAction::OpenNotebook(id);
                    }
                    ui.add_space(18.0);
                }

                // Título da grade
                let grid_title = if state.section == NavSection::All {
                    "Todos os Cadernos".to_string()
                } else {
                    state.section.title()
                };
                ui.label(RichText::new(grid_title).strong().size(15.0));
                ui.add_space(10.0);

                if visible.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(40.0);
                        let msg = if state.section == NavSection::Trash {
                            "A lixeira está vazia"
                        } else {
                            "Nenhum caderno nesta visualização"
                        };
                        ui.label(RichText::new(msg).size(15.0).color(pal.on_surface_variant));
                        if state.section != NavSection::Trash {
                            ui.add_space(8.0);
                            if ui.button("+ Criar novo caderno").clicked() {
                                open_new_dialog(state, settings);
                            }
                        }
                    });
                } else {
                    let cols = ((ui.available_width() / 184.0).floor() as usize).max(2);
                    let in_trash = state.section == NavSection::Trash;
                    let mut pending_op: Option<CardOp> = None;

                    for chunk in visible.chunks(cols) {
                        ui.horizontal(|ui| {
                            for nb in chunk {
                                if let Some(op) =
                                    draw_notebook_tile(ui, nb, in_trash, pal)
                                {
                                    pending_op = Some(op);
                                }
                                ui.add_space(18.0);
                            }
                        });
                        ui.add_space(18.0);
                    }

                    if let Some(op) = pending_op {
                        match op {
                            CardOp::Open(id) => action = LibraryAction::OpenNotebook(id),
                            CardOp::Rename(id, title) => state.rename_target = Some((id, title)),
                            CardOp::Move(id, folder) => state.move_target = Some((id, folder)),
                            CardOp::ToggleFav(id) => repo.toggle_favorite(&id),
                            CardOp::Duplicate(id) => {
                                repo.duplicate(&id);
                            }
                            CardOp::SetColor(id, col) => repo.set_color(&id, col),
                            CardOp::Trash(id) => repo.trash(&id),
                            CardOp::Restore(id) => repo.restore(&id),
                            CardOp::DeleteForever(id) => repo.delete_permanently(&id),
                        }
                    }
                }
            });
        });

    // Diálogo Novo Caderno
    if let Some(created_id) = show_new_notebook_dialog(ctx, state, repo, pal) {
        action = LibraryAction::OpenNotebook(created_id);
    }

    // Diálogo Nova Pasta
    if state.show_folder_dialog {
        let mut close = false;
        egui::Window::new("Nova pasta")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.folder_input)
                        .hint_text("Ex.: Cálculo, Química, Aulas…"),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Cancelar").clicked() {
                        close = true;
                    }
                    if ui.button("Criar").clicked() {
                        if !state.folder_input.trim().is_empty() {
                            repo.add_folder(&state.folder_input);
                        }
                        close = true;
                    }
                });
            });
        if close {
            state.show_folder_dialog = false;
        }
    }

    // Diálogo Renomear
    if let Some((id, mut title)) = state.rename_target.clone() {
        let mut keep = true;
        egui::Window::new("Renomear caderno")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.text_edit_singleline(&mut title);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Cancelar").clicked() {
                        keep = false;
                    }
                    if ui.button("Salvar").clicked() {
                        repo.rename(&id, &title);
                        keep = false;
                    }
                });
            });
        state.rename_target = if keep { Some((id, title)) } else { None };
    }

    // Diálogo Mover para Pasta
    if let Some((id, mut folder)) = state.move_target.clone() {
        let mut keep = true;
        egui::Window::new("Organizar em pasta")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut folder)
                        .hint_text("Nome da pasta (vazio remove)"),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(folder.is_empty(), "Sem pasta").clicked() {
                        folder.clear();
                    }
                    for f in &repo.folders {
                        if ui.selectable_label(&folder == f, f).clicked() {
                            folder = f.clone();
                        }
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Cancelar").clicked() {
                        keep = false;
                    }
                    if ui.button("Salvar").clicked() {
                        repo.set_folder(&id, &folder);
                        keep = false;
                    }
                });
            });
        state.move_target = if keep { Some((id, folder)) } else { None };
    }

    action
}

fn open_new_dialog(state: &mut LibraryUiState, settings: &AppSettings) {
    state.show_new_dialog = true;
    state.new_title.clear();
    state.new_tone = settings.paper_tone;
    state.new_pages = 5;
}

fn sidebar_item(
    ui: &mut egui::Ui,
    current: &mut NavSection,
    target: NavSection,
    icon: Icon,
    label: &str,
    count: Option<usize>,
    pal: &Palette,
) {
    let selected = *current == target;
    let fill = if selected {
        pal.primary_container
    } else {
        Color32::TRANSPARENT
    };
    let fg = if selected {
        pal.on_primary_container
    } else {
        pal.on_surface
    };
    let resp = egui::Frame::NONE
        .fill(fill)
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                inline_icon(ui, icon, 15.0, fg);
                ui.label(RichText::new(label).color(fg).size(13.5));
                if let Some(c) = count {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(c.to_string()).size(11.5).color(pal.on_surface_variant));
                    });
                }
            });
        })
        .response
        .interact(Sense::click());
    if resp.clicked() {
        *current = target;
    }
}

fn quick_action_card(
    ui: &mut egui::Ui,
    icon: Icon,
    title: &str,
    subtitle: &str,
    bg: Color32,
    fg: Color32,
) -> bool {
    let resp = egui::Frame::NONE
        .fill(bg)
        .corner_radius(14.0)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(18)))
        .show(ui, |ui| {
            ui.set_width(172.0);
            ui.horizontal(|ui| {
                inline_icon(ui, icon, 16.0, fg);
                ui.label(RichText::new(title).strong().size(13.5).color(fg));
            });
            ui.label(RichText::new(subtitle).size(11.0).color(fg.gamma_multiply(0.8)));
        })
        .response
        .interact(Sense::click());
    resp.clicked()
}

enum CardOp {
    Open(String),
    Rename(String, String),
    Move(String, String),
    ToggleFav(String),
    Duplicate(String),
    SetColor(String, u32),
    Trash(String),
    Restore(String),
    DeleteForever(String),
}

fn draw_notebook_tile(
    ui: &mut egui::Ui,
    nb: &Notebook,
    in_trash: bool,
    pal: &Palette,
) -> Option<CardOp> {
    let mut op = None;
    let card_w = 160.0;
    let cover_h = card_w / 0.75;

    ui.vertical(|ui| {
        ui.set_width(card_w);
        let (cover_rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, cover_h), Sense::click());
        let p = ui.painter();

        // Capa colorida
        p.rect_filled(cover_rect, 10.0, argb_opaque_egui(nb.color));
        // Lombada esquerda (13px) + costura
        let spine = Rect::from_min_size(cover_rect.min, Vec2::new(13.0, cover_h));
        p.rect_filled(spine, 4.0, Color32::from_black_alpha(46));
        p.line_segment(
            [Pos2::new(cover_rect.left() + 13.5, cover_rect.top()), Pos2::new(cover_rect.left() + 13.5, cover_rect.bottom())],
            Stroke::new(1.0_f32, Color32::from_white_alpha(36)),
        );

        // Etiqueta estilo Goodnotes
        let label_rect = Rect::from_min_max(
            Pos2::new(cover_rect.left() + 22.0, cover_rect.top() + 18.0),
            Pos2::new(cover_rect.right() - 12.0, cover_rect.top() + 74.0),
        );
        p.rect_filled(label_rect, 6.0, Color32::from_rgba_unmultiplied(255, 255, 255, 225));
        p.text(
            Pos2::new(label_rect.left() + 8.0, label_rect.top() + 10.0),
            egui::Align2::LEFT_TOP,
            nb.title.chars().take(18).collect::<String>(),
            egui::FontId::proportional(12.5),
            Color32::from_rgb(0x18, 0x1A, 0x20),
        );
        let sub = if nb.pdf_file.is_some() {
            "Documento PDF"
        } else {
            nb.paper.label()
        };
        p.text(
            Pos2::new(label_rect.left() + 8.0, label_rect.bottom() - 10.0),
            egui::Align2::LEFT_BOTTOM,
            sub,
            egui::FontId::proportional(10.5),
            Color32::from_rgb(0x5C, 0x63, 0x73),
        );

        // 3 linhas decorativas na base
        for i in 0..3 {
            let y = cover_rect.bottom() - 24.0 + i as f32 * 5.0;
            p.line_segment(
                [Pos2::new(cover_rect.left() + 24.0, y), Pos2::new(cover_rect.right() - 18.0, y)],
                Stroke::new(1.0_f32, Color32::from_white_alpha(45)),
            );
        }

        // Estrela favorito
        if nb.favorite {
            let star_rect = Rect::from_center_size(
                Pos2::new(cover_rect.right() - 18.0, cover_rect.bottom() - 18.0),
                Vec2::splat(16.0),
            );
            paint_icon(p, star_rect, Icon::Star, Color32::from_rgb(0xFF, 0xD4, 0x3B));
        }

        if resp.clicked() && !in_trash {
            op = Some(CardOp::Open(nb.id.clone()));
        }

        // Menu de contexto (clique direito)
        resp.context_menu(|ui| {
            if in_trash {
                if ui.button("Restaurar").clicked() {
                    op = Some(CardOp::Restore(nb.id.clone()));
                    ui.close_menu();
                }
                if ui.button("Excluir definitivamente").clicked() {
                    op = Some(CardOp::DeleteForever(nb.id.clone()));
                    ui.close_menu();
                }
            } else {
                if ui.button("Renomear").clicked() {
                    op = Some(CardOp::Rename(nb.id.clone(), nb.title.clone()));
                    ui.close_menu();
                }
                if ui.button("Mover para pasta…").clicked() {
                    op = Some(CardOp::Move(nb.id.clone(), nb.folder.clone()));
                    ui.close_menu();
                }
                let fav_lbl = if nb.favorite {
                    "Remover dos favoritos"
                } else {
                    "Favoritar"
                };
                if ui.button(fav_lbl).clicked() {
                    op = Some(CardOp::ToggleFav(nb.id.clone()));
                    ui.close_menu();
                }
                if ui.button("Duplicar").clicked() {
                    op = Some(CardOp::Duplicate(nb.id.clone()));
                    ui.close_menu();
                }
                ui.separator();
                ui.horizontal(|ui| {
                    for &c in COVER_COLORS.iter().take(7) {
                        let (r, cr) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                        ui.painter().circle_filled(r.center(), 8.0, argb_opaque_egui(c));
                        if cr.clicked() {
                            op = Some(CardOp::SetColor(nb.id.clone(), c));
                            ui.close_menu();
                        }
                    }
                });
                ui.separator();
                if ui.button("Mover para a lixeira").clicked() {
                    op = Some(CardOp::Trash(nb.id.clone()));
                    ui.close_menu();
                }
            }
        });

        ui.add_space(6.0);
        ui.label(RichText::new(&nb.title).strong().size(13.0));
        let meta = if nb.folder.is_empty() {
            format!("{} pág.", nb.pages.len())
        } else {
            format!("{} pág. · {}", nb.pages.len(), nb.folder)
        };
        ui.label(RichText::new(meta).size(11.0).color(pal.on_surface_variant));
    });

    op
}

fn show_new_notebook_dialog(
    ctx: &egui::Context,
    state: &mut LibraryUiState,
    repo: &mut LibraryRepository,
    pal: &Palette,
) -> Option<String> {
    if !state.show_new_dialog {
        return None;
    }
    let mut created = None;
    let mut close = false;

    egui::Window::new("Novo Caderno")
        .collapsible(false)
        .resizable(true)
        .default_width(680.0)
        .default_height(560.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let orient_lbl = if state.new_size == PageSize::Square {
                "Quadrado"
            } else if state.new_landscape {
                "Paisagem"
            } else {
                "Retrato"
            };
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.heading("Novo Caderno");
                    ui.label(
                        RichText::new(format!(
                            "{} ({orient_lbl}) · {} · {} página(s)",
                            state.new_size.label(),
                            state.new_paper.label(),
                            state.new_pages
                        ))
                        .size(12.0)
                        .color(pal.on_surface_variant),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(RichText::new("Criar caderno").strong()).clicked() {
                        let nb = repo.create(
                            &state.new_title,
                            state.new_color,
                            state.new_paper,
                            state.new_size,
                            &state.new_folder,
                            state.new_landscape,
                            state.new_pages,
                            state.new_tone,
                        );
                        created = Some(nb.id);
                        close = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        close = true;
                    }
                });
            });
            ui.separator();

            ui.columns(2, |cols| {
                // Coluna esquerda: Prévia + Tom + Orientação
                cols[0].vertical(|ui| {
                    let (w, h) = state.new_size.dimensions(state.new_landscape);
                    let ratio = (w / h).clamp(0.55, 1.75);
                    let ph = 180.0;
                    let pw = (ph * ratio).min(220.0);
                    draw_paper_thumb(
                        ui,
                        state.new_paper,
                        Vec2::new(pw, ph),
                        argb_opaque_egui(PaperPainter::paper_color(state.new_tone)),
                        state.new_tone == 3,
                    );
                    ui.add_space(10.0);
                    ui.label(RichText::new("Tom da folha").strong().size(12.5));
                    ui.horizontal(|ui| {
                        for (t, lbl) in [(0, "Branco"), (1, "Marfim"), (2, "Recicl."), (3, "Escuro")] {
                            if ui.selectable_label(state.new_tone == t, lbl).clicked() {
                                state.new_tone = t;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(RichText::new("Orientação").strong().size(12.5));
                    ui.add_enabled_ui(state.new_size != PageSize::Square, |ui| {
                        ui.horizontal(|ui| {
                            if ui.selectable_label(!state.new_landscape, "Retrato").clicked() {
                                state.new_landscape = false;
                            }
                            if ui.selectable_label(state.new_landscape, "Paisagem").clicked() {
                                state.new_landscape = true;
                            }
                        });
                    });
                });

                // Coluna direita: Título, Pasta, Capa, Tamanho, Pauta, Páginas
                egui::ScrollArea::vertical().show(&mut cols[1], |ui| {
                    ui.label("Título do caderno");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.new_title)
                            .hint_text("Ex.: Cálculo I, Notas de Aula…"),
                    );
                    ui.add_space(6.0);
                    ui.label("Pasta / Disciplina");
                    ui.text_edit_singleline(&mut state.new_folder);
                    if !repo.folders.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for f in &repo.folders {
                                if ui.selectable_label(&state.new_folder == f, f).clicked() {
                                    state.new_folder = f.clone();
                                }
                            }
                        });
                    }
                    ui.add_space(8.0);
                    ui.label("Cor da capa");
                    ui.horizontal_wrapped(|ui| {
                        for &c in &COVER_COLORS {
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                            ui.painter().circle_filled(r.center(), 10.0, argb_opaque_egui(c));
                            if state.new_color == c {
                                ui.painter().circle_stroke(
                                    r.center(),
                                    11.5,
                                    Stroke::new(2.0_f32, pal.primary),
                                );
                            }
                            if resp.clicked() {
                                state.new_color = c;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.label("Formato e tamanho da folha");
                    ui.horizontal_wrapped(|ui| {
                        for &s in PageSize::ALL {
                            if ui
                                .selectable_label(
                                    state.new_size == s,
                                    format!("{} · {}", s.label(), s.subtitle()),
                                )
                                .clicked()
                            {
                                state.new_size = s;
                                if s == PageSize::Widescreen {
                                    state.new_landscape = true;
                                }
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.label("Modelo de folha");
                    ui.horizontal_wrapped(|ui| {
                        for cat in ["Todas", "Básicas", "Escrita", "Exatas", "Estudo"] {
                            if ui.selectable_label(state.new_paper_cat == cat, cat).clicked() {
                                state.new_paper_cat = cat.to_string();
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for &pt in PaperType::ALL {
                            if state.new_paper_cat != "Todas" && pt.category() != state.new_paper_cat {
                                continue;
                            }
                            if ui.selectable_label(state.new_paper == pt, pt.label()).clicked() {
                                state.new_paper = pt;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.label("Páginas iniciais");
                    ui.horizontal(|ui| {
                        for n in [1, 5, 10, 20, 30] {
                            if ui
                                .selectable_label(state.new_pages == n, format!("{n} pág."))
                                .clicked()
                            {
                                state.new_pages = n;
                            }
                        }
                    });
                });
            });
        });

    if close {
        state.show_new_dialog = false;
    }
    created
}
