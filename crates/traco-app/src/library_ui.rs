use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use traco_core::doc::{PageSize, PaperType};
use traco_core::library::{LibraryRepository, Notebook, SortOrder, COVER_COLORS};
use traco_core::settings::AppSettings;
use traco_render::paper_painter::PaperPainter;
use traco_render::pdf_source::PdfSource;

use crate::components::{draw_brand_logo, draw_paper_thumb};
use crate::icons::{icon_button, inline_icon, paint_icon, Icon};
use crate::theme::{argb_opaque_egui, font_bold, font_medium, Palette};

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
            Self::Pdfs => "PDFs importados".into(),
            Self::Trash => "Lixeira".into(),
            Self::Folder(f) => f.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentsTab {
    All,
    Folders,
    Notebooks,
}

impl DocumentsTab {
    const ALL: &'static [Self] = &[Self::All, Self::Folders, Self::Notebooks];

    const fn label(self) -> &'static str {
        match self {
            Self::All => "Todos",
            Self::Folders => "Pastas",
            Self::Notebooks => "Cadernos",
        }
    }
}

pub struct LibraryUiState {
    pub section: NavSection,
    pub docs_tab: DocumentsTab,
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
    pub rename_folder_target: Option<(String, String)>,
    pub move_target: Option<(String, String)>,
    // Arrastar e soltar caderno para pasta: (notebook_id, notebook_title)
    pub dragging_notebook: Option<(String, String)>,
}

impl Default for LibraryUiState {
    fn default() -> Self {
        Self {
            section: NavSection::All,
            docs_tab: DocumentsTab::All,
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
            rename_folder_target: None,
            move_target: None,
            dragging_notebook: None,
        }
    }
}

pub enum LibraryAction {
    None,
    OpenNotebook(String),
    OpenSettings,
}

enum ExplorerItem {
    Folder { name: String, count: usize },
    Notebook(Notebook),
}

enum CardOp {
    Open(String),
    OpenFolder(String),
    RenameFolder(String),
    DeleteFolder(String),
    StartDragNotebook(String, String),
    DropNotebookInFolder(String, String),
    Rename(String, String),
    Move(String, String),
    ToggleFav(String),
    Duplicate(String),
    SetColor(String, u32),
    Trash(String),
    Restore(String),
    DeleteForever(String),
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
    let fav_count = active_notebooks.iter().filter(|n| n.favorite).count();
    let pdf_count = active_notebooks.iter().filter(|n| n.pdf_file.is_some()).count();
    let trash_count = repo.notebooks.iter().filter(|n| n.trashed_at.is_some()).count();

    let screen_w = ctx.screen_rect().width();
    let wide = screen_w >= 720.0;
    let pointer_pos = ctx.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
    let pointer_released = ctx.input(|i| i.pointer.any_released());
    let active_drag = state.dragging_notebook.clone();

    let mut pending_folder_op: Option<CardOp> = None;

    // Sidebar fixa desktop (232px)
    if wide {
        egui::SidePanel::left("library_sidebar")
            .exact_width(232.0)
            .frame(
                egui::Frame::NONE
                    .fill(pal.surface)
                    .stroke(Stroke::new(1.0_f32, pal.outline_variant)),
            )
            .show(ctx, |ui| {
                // Topo alinhado à barra de contexto (48px)
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(16, 0))
                    .show(ui, |ui| {
                        ui.set_height(48.0);
                        ui.horizontal_centered(|ui| {
                            draw_brand_logo(ui, 26.0);
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("Traço")
                                    .font(font_bold(15.5))
                                    .color(pal.on_surface),
                            );
                        });
                    });
                draw_hairline(ui, pal.outline_variant);

                // Navegação principal + Pastas
                let avail_h = (ui.available_height() - 48.0).max(120.0);
                egui::Frame::NONE
                    .inner_margin(egui::Margin::symmetric(8, 10))
                    .show(ui, |ui| {
                        ui.set_min_height(avail_h - 20.0);
                        egui::ScrollArea::vertical()
                            .id_salt("sidebar_scroll")
                            .max_height(avail_h - 20.0)
                            .show(ui, |ui| {
                                if sidebar_item(
                                    ui,
                                    state.section == NavSection::All,
                                    Icon::Library,
                                    "Documentos",
                                    Some(active_count),
                                    pal,
                                )
                                .clicked()
                                {
                                    state.section = NavSection::All;
                                    state.docs_tab = DocumentsTab::All;
                                }
                                if sidebar_item(
                                    ui,
                                    state.section == NavSection::Recents,
                                    Icon::Timer,
                                    "Recentes",
                                    None,
                                    pal,
                                )
                                .clicked()
                                {
                                    state.section = NavSection::Recents;
                                }
                                if sidebar_item(
                                    ui,
                                    state.section == NavSection::Favorites,
                                    Icon::Star,
                                    "Favoritos",
                                    if fav_count > 0 { Some(fav_count) } else { None },
                                    pal,
                                )
                                .clicked()
                                {
                                    state.section = NavSection::Favorites;
                                }
                                if sidebar_item(
                                    ui,
                                    state.section == NavSection::Pdfs,
                                    Icon::Pdf,
                                    "PDFs importados",
                                    if pdf_count > 0 { Some(pdf_count) } else { None },
                                    pal,
                                )
                                .clicked()
                                {
                                    state.section = NavSection::Pdfs;
                                }
                                if sidebar_item(
                                    ui,
                                    state.section == NavSection::Trash,
                                    Icon::Trash,
                                    "Lixeira",
                                    if trash_count > 0 {
                                        Some(trash_count)
                                    } else {
                                        None
                                    },
                                    pal,
                                )
                                .clicked()
                                {
                                    state.section = NavSection::Trash;
                                }

                                ui.add_space(16.0);

                                // Cabeçalho da seção Pastas (Sentence case, calmo)
                                ui.horizontal(|ui| {
                                    ui.add_space(10.0);
                                    ui.label(
                                        RichText::new("Pastas")
                                            .font(font_medium(11.5))
                                            .color(pal.on_surface_variant),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.add_space(6.0);
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("+")
                                                            .size(14.0)
                                                            .color(pal.on_surface_variant),
                                                    )
                                                    .frame(false),
                                                )
                                                .on_hover_text("Nova pasta")
                                                .clicked()
                                            {
                                                state.folder_input.clear();
                                                state.show_folder_dialog = true;
                                            }
                                        },
                                    );
                                });
                                ui.add_space(4.0);

                                if repo.folders.is_empty() {
                                    ui.horizontal(|ui| {
                                        ui.add_space(10.0);
                                        ui.label(
                                            RichText::new("Nenhuma pasta ainda")
                                                .size(12.0)
                                                .color(pal.on_surface_variant),
                                        );
                                    });
                                } else {
                                    let folders_clone = repo.folders.clone();
                                    for f in folders_clone {
                                        let count = repo
                                            .notebooks
                                            .iter()
                                            .filter(|n| n.trashed_at.is_none() && n.folder == f)
                                            .count();
                                        let selected = state.section == NavSection::Folder(f.clone());
                                        let resp = sidebar_item(
                                            ui,
                                            selected,
                                            Icon::Folder,
                                            &f,
                                            Some(count),
                                            pal,
                                        );
                                        if let Some((drag_id, _)) = &active_drag {
                                            if let Some(pp) = pointer_pos {
                                                if resp.rect.contains(pp) {
                                                    ui.painter().rect_stroke(
                                                        resp.rect,
                                                        8.0,
                                                        Stroke::new(2.0_f32, pal.primary),
                                                        egui::StrokeKind::Inside,
                                                    );
                                                    if pointer_released {
                                                        pending_folder_op = Some(
                                                            CardOp::DropNotebookInFolder(
                                                                drag_id.clone(),
                                                                f.clone(),
                                                            ),
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                        if resp.clicked() {
                                            state.section = NavSection::Folder(f.clone());
                                        }
                                        resp.context_menu(|ui| {
                                            if ui.button("Abrir pasta").clicked() {
                                                pending_folder_op = Some(CardOp::OpenFolder(f.clone()));
                                                ui.close_menu();
                                            }
                                            if ui.button("Renomear pasta").clicked() {
                                                pending_folder_op =
                                                    Some(CardOp::RenameFolder(f.clone()));
                                                ui.close_menu();
                                            }
                                            ui.separator();
                                            if ui
                                                .button(
                                                    RichText::new("Excluir pasta")
                                                        .color(Color32::from_rgb(0xE5, 0x48, 0x4D)),
                                                )
                                                .clicked()
                                            {
                                                pending_folder_op =
                                                    Some(CardOp::DeleteFolder(f.clone()));
                                                ui.close_menu();
                                            }
                                        });
                                    }
                                }
                            });
                    });

                // Rodapé discreto da sidebar
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(8, 8))
                        .show(ui, |ui| {
                            if sidebar_item(
                                ui,
                                false,
                                Icon::Settings,
                                "Configurações",
                                None,
                                pal,
                            )
                            .clicked()
                            {
                                action = LibraryAction::OpenSettings;
                            }
                        });
                    draw_hairline(ui, pal.outline_variant);
                });
            });
    }

    // Painel Principal
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(pal.background))
        .show(ctx, |ui| {
            // 1) Barra de contexto superior (48px) com Breadcrumb
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(if wide { 28 } else { 16 }, 0))
                .show(ui, |ui| {
                    ui.set_height(48.0);
                    ui.horizontal_centered(|ui| {
                        if let NavSection::Folder(fname) = &state.section {
                            let fname = fname.clone();
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Documentos")
                                            .size(13.0)
                                            .color(pal.on_surface_variant),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                state.section = NavSection::All;
                            }
                            ui.label(
                                RichText::new("/")
                                    .size(13.0)
                                    .color(pal.on_surface_variant),
                            );
                            ui.label(
                                RichText::new(fname)
                                    .font(font_medium(13.0))
                                    .color(pal.on_surface),
                            );
                        } else {
                            let sec_icon = match state.section {
                                NavSection::All => Icon::Library,
                                NavSection::Recents => Icon::Timer,
                                NavSection::Favorites => Icon::Star,
                                NavSection::Pdfs => Icon::Pdf,
                                NavSection::Trash => Icon::Trash,
                                NavSection::Folder(_) => Icon::Folder,
                            };
                            inline_icon(ui, sec_icon, 14.0, pal.on_surface_variant);
                            ui.label(
                                RichText::new(state.section.title())
                                    .font(font_medium(13.0))
                                    .color(pal.on_surface),
                            );
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !wide {
                                if icon_button(
                                    ui,
                                    Icon::Settings,
                                    "Configurações",
                                    Vec2::splat(28.0),
                                    Color32::TRANSPARENT,
                                    pal.on_surface_variant,
                                    6.0,
                                )
                                .clicked()
                                {
                                    action = LibraryAction::OpenSettings;
                                }
                            } else {
                                ui.label(
                                    RichText::new("Ctrl+N novo caderno")
                                        .size(11.5)
                                        .color(pal.on_surface_variant),
                                );
                            }
                        });
                    });
                });
            draw_hairline(ui, pal.outline_variant);

            // Área de conteúdo com rolagem
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(if wide { 32 } else { 16 }, 22))
                .show(ui, |ui| {
                    // Navegação compacta se janela estreita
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
                        });
                        ui.add_space(10.0);
                    }

                    let q = state.query.trim().to_lowercase();
                    let current_folder = match &state.section {
                        NavSection::Folder(f) => f.clone(),
                        _ => String::new(),
                    };

                    // Monta a lista de itens visíveis (em Documentos: pastas + cadernos soltos)
                    let mut explorer_items: Vec<ExplorerItem> = Vec::new();

                    if state.section == NavSection::All
                        && (state.docs_tab == DocumentsTab::All
                            || state.docs_tab == DocumentsTab::Folders)
                    {
                        let mut folders: Vec<String> = repo
                            .folders
                            .iter()
                            .filter(|f| q.is_empty() || f.to_lowercase().contains(&q))
                            .cloned()
                            .collect();
                        if state.sort == SortOrder::Name {
                            folders.sort_by_key(|a| a.to_lowercase());
                        }
                        for fname in folders {
                            let count = repo
                                .notebooks
                                .iter()
                                .filter(|n| n.trashed_at.is_none() && n.folder == fname)
                                .count();
                            explorer_items.push(ExplorerItem::Folder { name: fname, count });
                        }
                    }

                    let show_notebooks =
                        state.section != NavSection::All || state.docs_tab != DocumentsTab::Folders;

                    let mut visible_notebooks: Vec<Notebook> = if show_notebooks {
                        let mut list: Vec<Notebook> = match &state.section {
                            NavSection::All => repo
                                .notebooks
                                .iter()
                                .filter(|n| {
                                    n.trashed_at.is_none()
                                        && (!q.is_empty() || n.folder.is_empty())
                                })
                                .cloned()
                                .collect(),
                            NavSection::Recents => {
                                let mut r: Vec<Notebook> = repo
                                    .notebooks
                                    .iter()
                                    .filter(|n| n.trashed_at.is_none())
                                    .cloned()
                                    .collect();
                                r.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
                                r.truncate(12);
                                r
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

                        if !q.is_empty() {
                            list.retain(|n| {
                                n.title.to_lowercase().contains(&q)
                                    || n.folder.to_lowercase().contains(&q)
                            });
                        }

                        match state.sort {
                            SortOrder::Modified => {
                                list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at))
                            }
                            SortOrder::Created => {
                                list.sort_by(|a, b| b.created_at.cmp(&a.created_at))
                            }
                            SortOrder::Name => list
                                .sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
                        }
                        list
                    } else {
                        Vec::new()
                    };

                    for nb in visible_notebooks.drain(..) {
                        explorer_items.push(ExplorerItem::Notebook(nb));
                    }

                    // 2) Cabeçalho desktop: Título + Resumo real + Barra de ações compacta
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(state.section.title())
                                    .font(font_bold(21.0))
                                    .color(pal.on_surface),
                            );
                            let subtitle = match &state.section {
                                NavSection::All => {
                                    let f_n = repo.folders.len();
                                    let loose_n = repo
                                        .notebooks
                                        .iter()
                                        .filter(|n| n.trashed_at.is_none() && n.folder.is_empty())
                                        .count();
                                    let f_w = if f_n == 1 { "pasta" } else { "pastas" };
                                    let c_w = if loose_n == 1 {
                                        "caderno solto"
                                    } else {
                                        "cadernos soltos"
                                    };
                                    format!("{f_n} {f_w} · {loose_n} {c_w}")
                                }
                                NavSection::Folder(_) => {
                                    let n = explorer_items.len();
                                    let w = if n == 1 { "caderno" } else { "cadernos" };
                                    format!("{n} {w} nesta pasta")
                                }
                                NavSection::Trash => {
                                    let n = explorer_items.len();
                                    let w = if n == 1 { "item" } else { "itens" };
                                    format!("{n} {w} · remoção automática após 30 dias")
                                }
                                _ => {
                                    let n = explorer_items.len();
                                    let w = if n == 1 { "caderno" } else { "cadernos" };
                                    format!("{n} {w}")
                                }
                            };
                            ui.label(
                                RichText::new(subtitle)
                                    .size(12.5)
                                    .color(pal.on_surface_variant),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if state.section == NavSection::Trash {
                                if !explorer_items.is_empty()
                                    && ui.button("Esvaziar lixeira").clicked()
                                {
                                    repo.empty_trash();
                                }
                            } else {
                                // CTA primário único
                                if primary_button(ui, "+ Novo caderno", pal).clicked() {
                                    open_new_dialog(state, settings);
                                    state.new_folder = current_folder.clone();
                                }
                                if ui.button("Importar PDF").clicked() {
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
                                                        state.status_banner = Some(format!(
                                                            "Não foi possível importar: {e}"
                                                        ));
                                                    }
                                                }
                                            }
                                            Err(e) => {
                                                state.status_banner = Some(format!(
                                                    "Não foi possível importar: {e}"
                                                ));
                                            }
                                        }
                                    }
                                }
                                if ui.button("Nota rápida").clicked() {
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
                                if state.section == NavSection::All
                                    && ui.button("Nova pasta").clicked()
                                {
                                    state.folder_input.clear();
                                    state.show_folder_dialog = true;
                                }
                            }
                        });
                    });

                    if let Some(banner) = &state.status_banner {
                        ui.add_space(10.0);
                        egui::Frame::NONE
                            .fill(pal.primary_container)
                            .corner_radius(8.0)
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(banner)
                                        .size(12.5)
                                        .color(pal.on_primary_container),
                                );
                            });
                    }

                    ui.add_space(16.0);

                    // 3) Faixa de abas com indicador inferior de 2px + Busca + Ordenação
                    ui.horizontal(|ui| {
                        if state.section == NavSection::All {
                            for &tab in DocumentsTab::ALL {
                                if underline_tab(ui, tab.label(), state.docs_tab == tab, pal) {
                                    state.docs_tab = tab;
                                }
                                ui.add_space(12.0);
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            egui::ComboBox::from_id_salt("sort_combo")
                                .selected_text(state.sort.label())
                                .show_ui(ui, |ui| {
                                    for &o in SortOrder::ALL {
                                        ui.selectable_value(&mut state.sort, o, o.label());
                                    }
                                });
                            ui.add_space(6.0);
                            egui::Frame::NONE
                                .fill(pal.surface)
                                .stroke(Stroke::new(1.0_f32, pal.outline_variant))
                                .corner_radius(8.0)
                                .inner_margin(egui::Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        inline_icon(
                                            ui,
                                            Icon::Search,
                                            13.5,
                                            pal.on_surface_variant,
                                        );
                                        ui.add(
                                            egui::TextEdit::singleline(&mut state.query)
                                                .frame(false)
                                                .desired_width(if wide { 200.0 } else { 130.0 })
                                                .hint_text("Buscar caderno ou pasta…"),
                                        );
                                    });
                                });
                        });
                    });
                    ui.add_space(4.0);
                    draw_hairline(ui, pal.outline_variant);
                    ui.add_space(18.0);

                    // 4) Grade unificada (Pastas + Cadernos)
                    egui::ScrollArea::vertical()
                        .id_salt("library_grid_scroll")
                        .show(ui, |ui| {
                            if explorer_items.is_empty() {
                                ui.vertical_centered(|ui| {
                                    ui.add_space(56.0);
                                    let msg = if state.section == NavSection::Trash {
                                        "A lixeira está vazia"
                                    } else if !q.is_empty() {
                                        "Nenhum item encontrado para esta busca"
                                    } else {
                                        "Nenhum documento por aqui ainda"
                                    };
                                    ui.label(
                                        RichText::new(msg)
                                            .size(14.0)
                                            .color(pal.on_surface_variant),
                                    );
                                    if state.section != NavSection::Trash && q.is_empty() {
                                        ui.add_space(12.0);
                                        if primary_button(ui, "+ Novo caderno", pal).clicked() {
                                            open_new_dialog(state, settings);
                                            state.new_folder = current_folder.clone();
                                        }
                                    }
                                });
                            } else {
                                let card_w = 176.0;
                                let gap = 16.0;
                                let cols = ((ui.available_width() + gap) / (card_w + gap))
                                    .floor()
                                    .max(2.0) as usize;
                                let in_trash = state.section == NavSection::Trash;
                                let show_folder_origin = !q.is_empty()
                                    || matches!(
                                        state.section,
                                        NavSection::Recents
                                            | NavSection::Favorites
                                            | NavSection::Pdfs
                                    );
                                let mut pending_op: Option<CardOp> = None;

                                for chunk in explorer_items.chunks(cols) {
                                    ui.horizontal(|ui| {
                                        for item in chunk {
                                            let op = match item {
                                                ExplorerItem::Folder { name, count } => {
                                                    draw_folder_tile(
                                                        ui,
                                                        name,
                                                        *count,
                                                        card_w,
                                                        active_drag.as_ref().map(|(id, _)| id.as_str()),
                                                        pointer_pos,
                                                        pointer_released,
                                                        pal,
                                                    )
                                                }
                                                ExplorerItem::Notebook(nb) => draw_notebook_tile(
                                                    ui,
                                                    nb,
                                                    card_w,
                                                    in_trash,
                                                    show_folder_origin,
                                                    pal,
                                                ),
                                            };
                                            if op.is_some() {
                                                pending_op = op;
                                            }
                                            ui.add_space(gap);
                                        }
                                    });
                                    ui.add_space(gap);
                                }

                                if let Some(op) = pending_op {
                                    apply_card_op(op, state, repo, &mut action);
                                }
                            }
                        });
                });
        });

    if let Some(op) = pending_folder_op {
        apply_card_op(op, state, repo, &mut action);
    }

    // Fantasma flutuante durante arraste de caderno para pasta
    if let Some((_, drag_title)) = &state.dragging_notebook {
        if let Some(pp) = pointer_pos {
            egui::Area::new(egui::Id::new("dragging_nb_preview"))
                .fixed_pos(Pos2::new(pp.x + 12.0, pp.y + 12.0))
                .order(egui::Order::Tooltip)
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(pal.surface_variant)
                        .stroke(Stroke::new(1.5_f32, pal.primary))
                        .corner_radius(8.0)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                inline_icon(ui, Icon::Folder, 14.0, pal.primary);
                                ui.label(
                                    RichText::new(format!("Mover \"{drag_title}\""))
                                        .font(font_medium(12.0))
                                        .color(pal.on_surface),
                                );
                            });
                        });
                });
        }
        if pointer_released {
            state.dragging_notebook = None;
        }
    }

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
            .default_width(340.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Nome da pasta")
                        .size(12.5)
                        .color(pal.on_surface_variant),
                );
                ui.add_space(4.0);
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut state.folder_input)
                        .desired_width(f32::INFINITY)
                        .hint_text("Ex.: Cálculo, Física, Reuniões…"),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, "Criar pasta", pal).clicked() || enter {
                        if !state.folder_input.trim().is_empty() {
                            repo.add_folder(&state.folder_input);
                        }
                        close = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        close = true;
                    }
                });
            });
        if close {
            state.show_folder_dialog = false;
        }
    }

    // Diálogo Renomear Pasta
    if let Some((old_name, mut new_name)) = state.rename_folder_target.clone() {
        let mut keep = true;
        egui::Window::new("Renomear pasta")
            .collapsible(false)
            .resizable(false)
            .default_width(340.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut new_name).desired_width(f32::INFINITY),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    keep = false;
                }
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, "Salvar", pal).clicked() || enter {
                        let trimmed = new_name.trim().to_string();
                        if !trimmed.is_empty() {
                            repo.rename_folder(&old_name, &trimmed);
                            if state.section == NavSection::Folder(old_name.clone()) {
                                state.section = NavSection::Folder(trimmed);
                            }
                        }
                        keep = false;
                    }
                    if ui.button("Cancelar").clicked() {
                        keep = false;
                    }
                });
            });
        state.rename_folder_target = if keep {
            Some((old_name, new_name))
        } else {
            None
        };
    }

    // Diálogo Renomear Caderno
    if let Some((id, mut title)) = state.rename_target.clone() {
        let mut keep = true;
        egui::Window::new("Renomear caderno")
            .collapsible(false)
            .resizable(false)
            .default_width(340.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let resp =
                    ui.add(egui::TextEdit::singleline(&mut title).desired_width(f32::INFINITY));
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    keep = false;
                }
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, "Salvar", pal).clicked() || enter {
                        repo.rename(&id, &title);
                        keep = false;
                    }
                    if ui.button("Cancelar").clicked() {
                        keep = false;
                    }
                });
            });
        state.rename_target = if keep { Some((id, title)) } else { None };
    }

    // Diálogo Mover para Pasta
    if let Some((id, mut folder)) = state.move_target.clone() {
        let mut keep = true;
        egui::Window::new("Mover para pasta")
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut folder)
                        .desired_width(f32::INFINITY)
                        .hint_text("Nome da pasta (vazio deixa solto em Documentos)"),
                );
                ui.add_space(8.0);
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
                ui.add_space(12.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, "Salvar", pal).clicked() {
                        repo.set_folder(&id, &folder);
                        keep = false;
                    }
                    if ui.button("Cancelar").clicked() {
                        keep = false;
                    }
                });
            });
        state.move_target = if keep { Some((id, folder)) } else { None };
    }

    action
}

fn apply_card_op(
    op: CardOp,
    state: &mut LibraryUiState,
    repo: &mut LibraryRepository,
    action: &mut LibraryAction,
) {
    match op {
        CardOp::Open(id) => *action = LibraryAction::OpenNotebook(id),
        CardOp::OpenFolder(name) => state.section = NavSection::Folder(name),
        CardOp::RenameFolder(name) => state.rename_folder_target = Some((name.clone(), name)),
        CardOp::DeleteFolder(name) => {
            if state.section == NavSection::Folder(name.clone()) {
                state.section = NavSection::All;
            }
            repo.remove_folder(&name);
        }
        CardOp::StartDragNotebook(id, title) => {
            state.dragging_notebook = Some((id, title));
        }
        CardOp::DropNotebookInFolder(id, folder) => {
            repo.set_folder(&id, &folder);
            state.dragging_notebook = None;
            state.status_banner = Some(format!("Caderno movido para \"{folder}\"."));
        }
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

fn open_new_dialog(state: &mut LibraryUiState, settings: &AppSettings) {
    state.show_new_dialog = true;
    state.new_title.clear();
    state.new_tone = settings.paper_tone;
    state.new_pages = 5;
}

fn draw_hairline(ui: &mut egui::Ui, color: Color32) {
    let rect = ui.allocate_space(Vec2::new(ui.available_width(), 1.0)).1;
    ui.painter().line_segment(
        [
            Pos2::new(rect.left(), rect.center().y),
            Pos2::new(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0_f32, color),
    );
}

fn primary_button(ui: &mut egui::Ui, label: &str, pal: &Palette) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .font(font_medium(12.5))
                .color(pal.on_primary),
        )
        .fill(pal.primary)
        .stroke(Stroke::NONE)
        .corner_radius(8.0),
    )
}

fn underline_tab(ui: &mut egui::Ui, label: &str, active: bool, pal: &Palette) -> bool {
    let color = if active {
        pal.on_surface
    } else {
        pal.on_surface_variant
    };
    let text = RichText::new(label).font(font_medium(13.0)).color(color);
    let resp = ui.add(egui::Button::new(text).frame(false));
    if active {
        let r = resp.rect;
        ui.painter().line_segment(
            [
                Pos2::new(r.left(), r.bottom() + 4.0),
                Pos2::new(r.right(), r.bottom() + 4.0),
            ],
            Stroke::new(2.0_f32, pal.primary),
        );
    }
    resp.clicked()
}

fn sidebar_item(
    ui: &mut egui::Ui,
    selected: bool,
    icon: Icon,
    label: &str,
    count: Option<usize>,
    pal: &Palette,
) -> egui::Response {
    let desired = Vec2::new(ui.available_width(), 32.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hovered = resp.hovered();

    let fill = if selected || hovered {
        pal.surface_variant
    } else {
        Color32::TRANSPARENT
    };
    let fg = if selected || hovered {
        pal.on_surface
    } else {
        pal.on_surface_variant
    };

    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 8.0, fill);
    }

    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 18.0, rect.center().y),
        Vec2::splat(15.0),
    );
    paint_icon(ui.painter(), icon_rect, icon, fg);

    let font = if selected {
        font_medium(13.0)
    } else {
        egui::FontId::proportional(13.0)
    };
    ui.painter().text(
        Pos2::new(rect.left() + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        fg,
    );

    if let Some(c) = count {
        let badge_bg = if selected {
            pal.background
        } else {
            pal.surface_variant
        };
        let badge_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 18.0, rect.center().y),
            Vec2::new(22.0, 17.0),
        );
        ui.painter().rect_filled(badge_rect, 8.0, badge_bg);
        ui.painter().text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            c.to_string(),
            egui::FontId::proportional(11.0),
            if selected {
                pal.on_surface
            } else {
                pal.on_surface_variant
            },
        );
    }

    resp
}

#[allow(clippy::too_many_arguments)]
fn draw_folder_tile(
    ui: &mut egui::Ui,
    name: &str,
    count: usize,
    card_w: f32,
    dragging_nb_id: Option<&str>,
    pointer_pos: Option<Pos2>,
    pointer_released: bool,
    pal: &Palette,
) -> Option<CardOp> {
    let mut op = None;
    let card_h = 224.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click());
    let drop_hover = dragging_nb_id.is_some()
        && pointer_pos.map(|pp| rect.contains(pp)).unwrap_or(false);
    let hovered = resp.hovered() || drop_hover;

    let fill = if drop_hover {
        pal.primary_container
    } else if hovered {
        pal.surface_variant
    } else {
        pal.surface
    };
    let border = if drop_hover {
        pal.primary
    } else if hovered {
        pal.outline
    } else {
        pal.outline_variant
    };
    let border_w = if drop_hover { 2.0_f32 } else { 1.0_f32 };

    let p = ui.painter();
    p.rect(
        rect,
        10.0,
        fill,
        Stroke::new(border_w, border),
        egui::StrokeKind::Inside,
    );

    // Área visual superior com pasta azul em camadas (estilo referência macOS)
    let visual_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 12.0, rect.top() + 12.0),
        Pos2::new(rect.right() - 12.0, rect.bottom() - 56.0),
    );
    draw_layered_blue_folder(p, visual_rect, drop_hover);

    // Título e contagem
    let display_name: String = name.chars().take(19).collect();
    p.text(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 36.0),
        egui::Align2::LEFT_CENTER,
        display_name,
        font_medium(13.5),
        pal.on_surface,
    );
    let sub = if drop_hover {
        "Soltar para adicionar".to_string()
    } else if count == 0 {
        "Vazia".to_string()
    } else if count == 1 {
        "1 caderno".to_string()
    } else {
        format!("{count} cadernos")
    };
    p.text(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 18.0),
        egui::Align2::LEFT_CENTER,
        sub,
        egui::FontId::proportional(11.5),
        if drop_hover {
            pal.primary
        } else {
            pal.on_surface_variant
        },
    );

    if let Some(drag_id) = dragging_nb_id {
        if drop_hover && pointer_released {
            op = Some(CardOp::DropNotebookInFolder(
                drag_id.to_string(),
                name.to_string(),
            ));
        }
    } else if resp.clicked() {
        op = Some(CardOp::OpenFolder(name.to_string()));
    }

    resp.context_menu(|ui| {
        if ui.button("Abrir pasta").clicked() {
            op = Some(CardOp::OpenFolder(name.to_string()));
            ui.close_menu();
        }
        if ui.button("Renomear pasta").clicked() {
            op = Some(CardOp::RenameFolder(name.to_string()));
            ui.close_menu();
        }
        ui.separator();
        if ui
            .button(RichText::new("Excluir pasta").color(Color32::from_rgb(0xE5, 0x48, 0x4D)))
            .clicked()
        {
            op = Some(CardOp::DeleteFolder(name.to_string()));
            ui.close_menu();
        }
    });

    op
}

/// Pasta volumétrica azul em duas camadas (aba traseira mais escura + corpo frontal claro + vincos suaves).
fn draw_layered_blue_folder(p: &egui::Painter, area: Rect, highlight: bool) {
    let fw = (area.width() * 0.80).min(118.0);
    let fh = fw * 0.78;
    let frect = Rect::from_center_size(area.center(), Vec2::new(fw, fh));

    // Sombra suave na base
    let shadow_rect = Rect::from_min_max(
        Pos2::new(frect.left() + 4.0, frect.bottom() - 8.0),
        Pos2::new(frect.right() - 4.0, frect.bottom() + 4.0),
    );
    p.rect_filled(shadow_rect, 8.0, Color32::from_black_alpha(44));

    // Camada traseira: aba superior esquerda + ombro
    let back_col = if highlight {
        Color32::from_rgb(0x2F, 0x9B, 0xF2)
    } else {
        Color32::from_rgb(0x25, 0x8A, 0xDF)
    };
    let tab_w = fw * 0.42;
    let tab_h = fh * 0.22;
    let tab_rect = Rect::from_min_size(frect.min, Vec2::new(tab_w, tab_h + 10.0));
    p.rect_filled(tab_rect, 9.0, back_col);

    // Transição suave entre aba e ombro
    let back_body = Rect::from_min_max(
        Pos2::new(frect.left(), frect.top() + tab_h * 0.58),
        Pos2::new(frect.right(), frect.bottom() - 4.0),
    );
    p.rect_filled(back_body, 10.0, back_col);

    // Corpo frontal mais claro com brilho no topo
    let front_col = if highlight {
        Color32::from_rgb(0x74, 0xCE, 0xFF)
    } else {
        Color32::from_rgb(0x5E, 0xC2, 0xFA)
    };
    let front_rect = Rect::from_min_max(
        Pos2::new(frect.left(), frect.top() + tab_h * 0.92),
        frect.max,
    );
    p.rect_filled(front_rect, 10.0, front_col);

    // Realce superior sutil no lábio frontal
    p.line_segment(
        [
            Pos2::new(front_rect.left() + 8.0, front_rect.top() + 1.0),
            Pos2::new(front_rect.right() - 8.0, front_rect.top() + 1.0),
        ],
        Stroke::new(1.2_f32, Color32::from_white_alpha(95)),
    );

    // Duas faixas sutis de vinco próximas à base (como na referência)
    let crease_y1 = front_rect.bottom() - 10.0;
    let crease_y2 = front_rect.bottom() - 6.0;
    p.line_segment(
        [
            Pos2::new(front_rect.left() + 2.0, crease_y1),
            Pos2::new(front_rect.right() - 2.0, crease_y1),
        ],
        Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(0x28, 0x8F, 0xE0, 68)),
    );
    p.line_segment(
        [
            Pos2::new(front_rect.left() + 3.0, crease_y2),
            Pos2::new(front_rect.right() - 3.0, crease_y2),
        ],
        Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(0x28, 0x8F, 0xE0, 50)),
    );
}

fn draw_notebook_tile(
    ui: &mut egui::Ui,
    nb: &Notebook,
    card_w: f32,
    in_trash: bool,
    show_folder_origin: bool,
    pal: &Palette,
) -> Option<CardOp> {
    let mut op = None;
    let card_h = 224.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, card_h), Sense::click_and_drag());
    let hovered = resp.hovered();

    let fill = if hovered {
        pal.surface_variant
    } else {
        pal.surface
    };
    let border = if hovered {
        pal.outline
    } else {
        pal.outline_variant
    };

    let p = ui.painter();
    p.rect(
        rect,
        10.0,
        fill,
        Stroke::new(1.0_f32, border),
        egui::StrokeKind::Inside,
    );

    // Capa colorida limpa (sem repetição de título nem linhas decorativas)
    let cover_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 12.0, rect.top() + 12.0),
        Pos2::new(rect.right() - 12.0, rect.bottom() - 56.0),
    );
    p.rect_filled(cover_rect, 8.0, argb_opaque_egui(nb.color));

    // Lombada sutil
    let spine = Rect::from_min_size(cover_rect.min, Vec2::new(10.0, cover_rect.height()));
    p.rect_filled(spine, 4.0, Color32::from_black_alpha(52));
    p.line_segment(
        [
            Pos2::new(cover_rect.left() + 10.5, cover_rect.top()),
            Pos2::new(cover_rect.left() + 10.5, cover_rect.bottom()),
        ],
        Stroke::new(1.0_f32, Color32::from_white_alpha(32)),
    );

    // Etiqueta discreta do tipo de papel/PDF no canto inferior esquerdo da capa
    let kind_label = if nb.pdf_file.is_some() {
        "PDF"
    } else {
        nb.paper.label()
    };
    let tag_w = (kind_label.chars().count() as f32 * 6.4 + 14.0).min(cover_rect.width() - 28.0);
    let tag_rect = Rect::from_min_size(
        Pos2::new(cover_rect.left() + 18.0, cover_rect.bottom() - 28.0),
        Vec2::new(tag_w, 18.0),
    );
    p.rect_filled(tag_rect, 5.0, Color32::from_black_alpha(72));
    p.text(
        Pos2::new(tag_rect.left() + 7.0, tag_rect.center().y),
        egui::Align2::LEFT_CENTER,
        kind_label,
        egui::FontId::proportional(10.5),
        Color32::from_rgba_unmultiplied(255, 255, 255, 230),
    );

    // Estrela favorito
    if nb.favorite {
        let star_rect = Rect::from_center_size(
            Pos2::new(cover_rect.right() - 14.0, cover_rect.top() + 14.0),
            Vec2::splat(14.0),
        );
        paint_icon(p, star_rect, Icon::Star, Color32::from_rgb(0xFF, 0xD4, 0x3B));
    }

    // Título e metadados abaixo da capa
    let display_title: String = nb.title.chars().take(19).collect();
    p.text(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 36.0),
        egui::Align2::LEFT_CENTER,
        display_title,
        font_medium(13.5),
        pal.on_surface,
    );
    let meta = if show_folder_origin && !nb.folder.is_empty() {
        format!("{} pág. · {}", nb.pages.len(), nb.folder)
    } else {
        format!("{} pág.", nb.pages.len())
    };
    p.text(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 18.0),
        egui::Align2::LEFT_CENTER,
        meta,
        egui::FontId::proportional(11.5),
        pal.on_surface_variant,
    );

    if !in_trash && resp.drag_started() {
        op = Some(CardOp::StartDragNotebook(nb.id.clone(), nb.title.clone()));
    } else if resp.clicked() && !in_trash {
        op = Some(CardOp::Open(nb.id.clone()));
    }

    // Menu de contexto (clique direito)
    resp.context_menu(|ui| {
        if in_trash {
            if ui.button("Restaurar").clicked() {
                op = Some(CardOp::Restore(nb.id.clone()));
                ui.close_menu();
            }
            if ui
                .button(
                    RichText::new("Excluir definitivamente")
                        .color(Color32::from_rgb(0xE5, 0x48, 0x4D)),
                )
                .clicked()
            {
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
                    ui.painter()
                        .circle_filled(r.center(), 8.0, argb_opaque_egui(c));
                    if cr.clicked() {
                        op = Some(CardOp::SetColor(nb.id.clone(), c));
                        ui.close_menu();
                    }
                }
            });
            ui.separator();
            if ui
                .button(
                    RichText::new("Mover para a lixeira")
                        .color(Color32::from_rgb(0xE5, 0x48, 0x4D)),
                )
                .clicked()
            {
                op = Some(CardOp::Trash(nb.id.clone()));
                ui.close_menu();
            }
        }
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
                    ui.label(
                        RichText::new("Novo caderno")
                            .font(font_bold(17.0))
                            .color(pal.on_surface),
                    );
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
                    if primary_button(ui, "Criar caderno", pal).clicked() {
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
            ui.add_space(6.0);
            draw_hairline(ui, pal.outline_variant);
            ui.add_space(10.0);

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
                    ui.add_space(12.0);
                    ui.label(RichText::new("Tom da folha").font(font_medium(12.5)));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        for (t, lbl) in [(0, "Branco"), (1, "Marfim"), (2, "Recicl."), (3, "Escuro")]
                        {
                            if ui.selectable_label(state.new_tone == t, lbl).clicked() {
                                state.new_tone = t;
                            }
                        }
                    });
                    ui.add_space(10.0);
                    ui.label(RichText::new("Orientação").font(font_medium(12.5)));
                    ui.add_space(4.0);
                    ui.add_enabled_ui(state.new_size != PageSize::Square, |ui| {
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(!state.new_landscape, "Retrato")
                                .clicked()
                            {
                                state.new_landscape = false;
                            }
                            if ui
                                .selectable_label(state.new_landscape, "Paisagem")
                                .clicked()
                            {
                                state.new_landscape = true;
                            }
                        });
                    });
                });

                // Coluna direita: Título, Pasta, Capa, Tamanho, Pauta, Páginas
                egui::ScrollArea::vertical().show(&mut cols[1], |ui| {
                    ui.label(RichText::new("Título do caderno").font(font_medium(12.5)));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.new_title)
                            .desired_width(f32::INFINITY)
                            .hint_text("Ex.: Cálculo I, Notas de Aula…"),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new("Pasta").font(font_medium(12.5)));
                    ui.add(
                        egui::TextEdit::singleline(&mut state.new_folder)
                            .desired_width(f32::INFINITY)
                            .hint_text("Opcional"),
                    );
                    if !repo.folders.is_empty() {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for f in &repo.folders {
                                if ui.selectable_label(&state.new_folder == f, f).clicked() {
                                    state.new_folder = f.clone();
                                }
                            }
                        });
                    }
                    ui.add_space(10.0);
                    ui.label(RichText::new("Cor da capa").font(font_medium(12.5)));
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for &c in &COVER_COLORS {
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                            ui.painter()
                                .circle_filled(r.center(), 10.0, argb_opaque_egui(c));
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
                    ui.add_space(10.0);
                    ui.label(RichText::new("Formato e tamanho da folha").font(font_medium(12.5)));
                    ui.add_space(4.0);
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
                    ui.add_space(10.0);
                    ui.label(RichText::new("Modelo de folha").font(font_medium(12.5)));
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for cat in ["Todas", "Básicas", "Escrita", "Exatas", "Estudo"] {
                            if ui.selectable_label(state.new_paper_cat == cat, cat).clicked() {
                                state.new_paper_cat = cat.to_string();
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for &pt in PaperType::ALL {
                            if state.new_paper_cat != "Todas"
                                && pt.category() != state.new_paper_cat
                            {
                                continue;
                            }
                            if ui
                                .selectable_label(state.new_paper == pt, pt.label())
                                .clicked()
                            {
                                state.new_paper = pt;
                            }
                        }
                    });
                    ui.add_space(10.0);
                    ui.label(RichText::new("Páginas iniciais").font(font_medium(12.5)));
                    ui.add_space(4.0);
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
