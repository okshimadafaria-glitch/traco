use eframe::egui::{self, Color32, Pos2, RichText, Sense, Stroke, Vec2};
use traco_core::doc::PaperType;
use traco_core::eraser::EraserMode;
use traco_core::library::{LibraryRepository, Notebook};
use traco_core::model::{PenType, StrokeStyle, StrokeWidth};
use traco_core::settings::{AppSettings, LaserMode, ToolbarPosition};
use traco_core::shapes::{ShapeFactory, ShapeKind};
use traco_render::exporter::Exporter;
use traco_render::paper_painter::PaperPainter;

use crate::canvas::{CanvasController, ToolSelection};
use crate::components::{draw_color_wheel, draw_shape_preview, draw_timer_badge};
use crate::icons::{
    flat_icon_button, icon_button, inline_icon, paint_chevron_down, paint_grip_dots, paint_icon,
    Icon,
};
use crate::theme::{
    argb_opaque_egui, font_medium, Palette, BRAND_INDIGO, HIGHLIGHTER_COLORS, LASER_COLORS,
    LASER_WIDTH_PRESETS, TOP_HAIRLINE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivePopover {
    None,
    PenCalibration,
    DashStyle,
    ColorWheel,
    Shapes,
    ScreenOptions,
    Customize,
    More,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarTool {
    Pen,
    Highlighter,
    Eraser,
    Lasso,
    Shapes,
    Text,
    Image,
    Laser,
}

impl BarTool {
    pub const ALL: &'static [Self] = &[
        Self::Pen,
        Self::Highlighter,
        Self::Eraser,
        Self::Lasso,
        Self::Shapes,
        Self::Text,
        Self::Image,
        Self::Laser,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Pen => "pen",
            Self::Highlighter => "highlighter",
            Self::Eraser => "eraser",
            Self::Lasso => "lasso",
            Self::Shapes => "shapes",
            Self::Text => "text",
            Self::Image => "image",
            Self::Laser => "laser",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Pen => "Caneta",
            Self::Highlighter => "Marca-texto",
            Self::Eraser => "Borracha",
            Self::Lasso => "Laço",
            Self::Shapes => "Formas",
            Self::Text => "Texto",
            Self::Image => "Imagem",
            Self::Laser => "Laser",
        }
    }

    pub fn icon(self, active_pen: PenType) -> Icon {
        match self {
            Self::Pen => Icon::for_pen(active_pen),
            Self::Highlighter => Icon::Highlighter,
            Self::Eraser => Icon::Eraser,
            Self::Lasso => Icon::Lasso,
            Self::Shapes => Icon::Shapes,
            Self::Text => Icon::Text,
            Self::Image => Icon::Image,
            Self::Laser => Icon::Laser,
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|t| t.id() == id)
    }

    pub fn ordered(ids: &[String]) -> Vec<Self> {
        let mut out = Vec::new();
        for id in ids {
            if let Some(t) = Self::from_id(id) {
                if !out.contains(&t) {
                    out.push(t);
                }
            }
        }
        if !out.contains(&Self::Pen) {
            out.insert(0, Self::Pen);
        }
        out
    }
}

pub fn size_presets(pen: PenType) -> [f32; 3] {
    match pen {
        PenType::Fountain => [4.5, 8.5, 14.0],
        PenType::Ballpoint => [3.2, 5.8, 10.0],
        PenType::Brush => [8.0, 17.0, 30.0],
        PenType::Pencil => [3.2, 5.5, 9.0],
        PenType::Fineliner => [2.2, 4.0, 7.0],
        PenType::Highlighter => [32.0, 56.0, 92.0],
    }
}

pub struct EditorUiState {
    pub active_pen: PenType,
    pub active_shape: ShapeKind,
    pub hand_move_mode: bool,
    pub popover: ActivePopover,
    pub focus_mode: bool,
    pub os_fullscreen_applied: bool,
    pub focus_minimized: bool,
    pub shape_group_filter: String,
    pub recolor_expanded: bool,
    // Barra arrastável estilo Photoshop
    pub dragging_toolbar: bool,
    // Digitação direta do número da página
    pub page_input_active: bool,
    pub page_input_buf: String,
    pub page_input_just_opened: bool,
    // Sub-barra flutuante com auto-recolher por proximidade do mouse
    pub sub_bar_reveal_until_s: f64,
    pub sub_bar_last_rect: Option<egui::Rect>,
}

impl Default for EditorUiState {
    fn default() -> Self {
        Self {
            active_pen: PenType::Fountain,
            active_shape: ShapeKind::Rect,
            hand_move_mode: true,
            popover: ActivePopover::None,
            focus_mode: false,
            os_fullscreen_applied: false,
            focus_minimized: false,
            shape_group_filter: "Todas".to_string(),
            recolor_expanded: false,
            dragging_toolbar: false,
            page_input_active: false,
            page_input_buf: String::new(),
            page_input_just_opened: false,
            sub_bar_reveal_until_s: 0.0,
            sub_bar_last_rect: None,
        }
    }
}

pub enum EditorAction {
    None,
    CloseToLibrary,
    OpenSettings,
    ReloadNotebook(usize),
}

#[allow(clippy::too_many_arguments)]
pub fn show_editor_screen(
    ctx: &egui::Context,
    notebook: &Notebook,
    repo: &mut LibraryRepository,
    settings: &mut AppSettings,
    canvas: &mut CanvasController,
    ui_state: &mut EditorUiState,
    pal: &Palette,
    now_ms: u64,
) -> EditorAction {
    let mut action = EditorAction::None;
    let now_s = ctx.input(|i| i.time);
    let mut settings_changed = false;

    // Atalhos globais do Editor (F11 Tela Limpa, Esc, 1..7 ferramentas, Ctrl+E Exportar PDF)
    if !ctx.wants_keyboard_input() {
        ctx.input(|i| {
            if i.key_pressed(egui::Key::F11) {
                ui_state.focus_mode = !ui_state.focus_mode;
                ui_state.popover = ActivePopover::None;
            }
            if i.key_pressed(egui::Key::Escape) {
                if ui_state.popover != ActivePopover::None {
                    ui_state.popover = ActivePopover::None;
                } else if ui_state.focus_mode {
                    ui_state.focus_mode = false;
                }
            }
            let tools = BarTool::ordered(&settings.bar_tools);
            let num_keys = [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
                egui::Key::Num8,
            ];
            for (idx, k) in num_keys.iter().enumerate() {
                if !i.modifiers.ctrl && !i.modifiers.command && i.key_pressed(*k) {
                    if let Some(&t) = tools.get(idx) {
                        select_bar_tool(t, ui_state, settings, canvas, now_s);
                    }
                }
            }
        });
        if ctx.input(|i| (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(egui::Key::E)) {
            trigger_export_pdf(notebook, repo, canvas, settings, now_s);
        }
    }

    // Sincroniza tela cheia REAL do sistema operacional (sem barra de título -, □, X)
    if ui_state.os_fullscreen_applied != ui_state.focus_mode {
        ui_state.os_fullscreen_applied = ui_state.focus_mode;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(ui_state.focus_mode));
    }

    let effective_tone = if notebook.paper_tone >= 0 {
        notebook.paper_tone
    } else {
        settings.paper_tone
    };

    // 1) Barra Principal acoplável estilo Photoshop (Topo / Inferior / Esquerda / Direita)
    let mut toolbar_rect = egui::Rect::NOTHING;
    if !ui_state.focus_mode {
        let bar_frame = egui::Frame::NONE
            .fill(pal.top_bar)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .stroke(Stroke::new(1.0_f32, TOP_HAIRLINE));

        let bar_pos = settings.toolbar_position;
        let is_horizontal = matches!(bar_pos, ToolbarPosition::Top | ToolbarPosition::Bottom);

        let render_bar = |ui: &mut egui::Ui| {
            let draw_contents = |ui: &mut egui::Ui| {
                // Alça de arraste estilo Photoshop (grip 6 pontos)
                let grip_size = if is_horizontal {
                    Vec2::new(14.0, 28.0)
                } else {
                    Vec2::new(28.0, 14.0)
                };
                let (grip_rect, grip_resp) = ui.allocate_exact_size(grip_size, Sense::drag());
                let grip_col = if ui_state.dragging_toolbar || grip_resp.hovered() {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(0x74, 0x7B, 0x8A)
                };
                paint_grip_dots(ui.painter(), grip_rect, is_horizontal, grip_col);
                if grip_resp.drag_started() {
                    ui_state.dragging_toolbar = true;
                }
                grip_resp.on_hover_text("Arraste para fixar a barra no topo, laterais ou base");

                // Biblioteca + Título (título visível na barra horizontal)
                if top_bar_icon_btn(ui, Icon::Library, "Voltar à Biblioteca", false) {
                    if ui_state.focus_mode {
                        ui_state.focus_mode = false;
                        ui_state.os_fullscreen_applied = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
                    }
                    canvas.save_now();
                    repo.set_last_page(&notebook.id, canvas.current_page);
                    action = EditorAction::CloseToLibrary;
                }
                if is_horizontal {
                    ui.label(
                        RichText::new(notebook.title.chars().take(22).collect::<String>())
                            .font(font_medium(13.0))
                            .color(Color32::WHITE),
                    );
                }
                ui.separator();
                ui.add_enabled_ui(canvas.history.can_undo(), |ui| {
                    if top_bar_icon_btn(ui, Icon::Undo, "Desfazer (Ctrl+Z)", false) {
                        canvas.undo(now_s);
                    }
                });
                ui.add_enabled_ui(canvas.history.can_redo(), |ui| {
                    if top_bar_icon_btn(ui, Icon::Redo, "Refazer (Ctrl+Shift+Z)", false) {
                        canvas.redo(now_s);
                    }
                });

                ui.separator();

                // Ferramentas ordenadas + Mão/Mover
                let tools = BarTool::ordered(&settings.bar_tools);
                for t in tools {
                    let active = is_bar_tool_active(t, canvas.tool);
                    if top_bar_icon_btn(ui, t.icon(ui_state.active_pen), t.label(), active) {
                        ui_state.sub_bar_reveal_until_s = now_s + 1.8;
                        if active && t == BarTool::Pen {
                            toggle_popover(&mut ui_state.popover, ActivePopover::PenCalibration);
                        } else if active && t == BarTool::Shapes {
                            toggle_popover(&mut ui_state.popover, ActivePopover::Shapes);
                        } else {
                            select_bar_tool(t, ui_state, settings, canvas, now_s);
                        }
                    }
                }
                ui.separator();
                let hand_active = matches!(canvas.tool, ToolSelection::Hand { .. });
                let hand_tip = if hand_active && ui_state.hand_move_mode {
                    "Mover elementos (clique novamente para alternar com Mão)"
                } else if hand_active {
                    "Mão / navegar visualização (clique novamente para alternar com Mover)"
                } else {
                    "Mover elementos / Mão (navegar página)"
                };
                if top_bar_icon_btn(ui, Icon::Hand, hand_tip, hand_active) {
                    ui_state.popover = ActivePopover::None;
                    ui_state.sub_bar_reveal_until_s = now_s + 1.8;
                    if hand_active {
                        ui_state.hand_move_mode = !ui_state.hand_move_mode;
                    }
                    canvas.tool = ToolSelection::Hand {
                        move_mode: ui_state.hand_move_mode,
                    };
                }

                // Ações da direita / base: Página X/Y (editável), Nova página, Exportar, Tela Limpa, Mais
                let end_layout = if is_horizontal {
                    egui::Layout::right_to_left(egui::Align::Center)
                } else {
                    egui::Layout::bottom_up(egui::Align::Center)
                };
                ui.with_layout(end_layout, |ui| {
                    if top_bar_icon_btn(
                        ui,
                        Icon::More,
                        "Mais opções",
                        ui_state.popover == ActivePopover::More,
                    ) {
                        toggle_popover(&mut ui_state.popover, ActivePopover::More);
                    }
                    if top_bar_icon_btn(ui, Icon::Fullscreen, "Tela limpa (F11)", false) {
                        ui_state.focus_mode = true;
                        ui_state.popover = ActivePopover::None;
                    }
                    if top_bar_icon_btn(ui, Icon::Export, "Exportar PDF (Ctrl+E)", false) {
                        trigger_export_pdf(notebook, repo, canvas, settings, now_s);
                    }
                    if top_bar_icon_btn(ui, Icon::AddPage, "Adicionar página", false) {
                        canvas.save_now();
                        if let Some(new_idx) = repo.add_page(&notebook.id, canvas.current_page) {
                            action = EditorAction::ReloadNotebook(new_idx);
                        }
                    }

                    // Indicador de página X/Y: clique no número para digitar a página desejada
                    let total_pages = canvas.page_count().max(1);
                    let cur_one_based = canvas.current_page + 1;
                    let pill_fill = if ui_state.popover == ActivePopover::ScreenOptions
                        || ui_state.page_input_active
                    {
                        BRAND_INDIGO
                    } else {
                        Color32::from_white_alpha(20)
                    };
                    egui::Frame::NONE
                        .fill(pill_fill)
                        .corner_radius(7.0)
                        .inner_margin(egui::Margin::symmetric(if is_horizontal { 7 } else { 4 }, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if ui_state.page_input_active {
                                    let te = ui.add(
                                        egui::TextEdit::singleline(&mut ui_state.page_input_buf)
                                            .desired_width(28.0)
                                            .frame(false)
                                            .text_color(Color32::WHITE)
                                            .font(font_medium(12.0)),
                                    );
                                    if ui_state.page_input_just_opened {
                                        te.request_focus();
                                        ui_state.page_input_just_opened = false;
                                    }
                                    if is_horizontal {
                                        ui.label(
                                            RichText::new(format!("/{total_pages}"))
                                                .color(Color32::from_white_alpha(190))
                                                .size(12.0),
                                        );
                                    }
                                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                                    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                                    if enter {
                                        if let Ok(p) = ui_state.page_input_buf.trim().parse::<usize>()
                                        {
                                            let target = p.clamp(1, total_pages) - 1;
                                            canvas.scroll_to_page(target);
                                        }
                                        ui_state.page_input_active = false;
                                    } else if esc || te.lost_focus() {
                                        ui_state.page_input_active = false;
                                    }
                                } else {
                                    let lbl = if is_horizontal {
                                        format!("{cur_one_based}/{total_pages}")
                                    } else {
                                        format!("{cur_one_based}")
                                    };
                                    let num_resp = ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(lbl)
                                                    .color(Color32::WHITE)
                                                    .font(font_medium(12.0)),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Clique para digitar o número da página");
                                    if num_resp.clicked() {
                                        ui_state.page_input_active = true;
                                        ui_state.page_input_buf = cur_one_based.to_string();
                                        ui_state.page_input_just_opened = true;
                                    }
                                }

                                if is_horizontal {
                                    let (chev_rect, chev_resp) = ui
                                        .allocate_exact_size(Vec2::new(14.0, 18.0), Sense::click());
                                    paint_chevron_down(
                                        ui.painter(),
                                        chev_rect.center(),
                                        8.5,
                                        Color32::WHITE,
                                    );
                                    if chev_resp
                                        .on_hover_text("Opções de página e visualização")
                                        .clicked()
                                    {
                                        toggle_popover(
                                            &mut ui_state.popover,
                                            ActivePopover::ScreenOptions,
                                        );
                                    }
                                }
                            });
                        });
                });
            };

            if is_horizontal {
                ui.horizontal_centered(draw_contents);
            } else {
                ui.vertical_centered(draw_contents);
            }
        };

        toolbar_rect = match bar_pos {
            ToolbarPosition::Top => egui::TopBottomPanel::top("traco_top_bar")
                .exact_height(46.0)
                .frame(bar_frame)
                .show(ctx, render_bar)
                .response
                .rect,
            ToolbarPosition::Bottom => egui::TopBottomPanel::bottom("traco_top_bar")
                .exact_height(46.0)
                .frame(bar_frame)
                .show(ctx, render_bar)
                .response
                .rect,
            ToolbarPosition::Left => egui::SidePanel::left("traco_top_bar")
                .exact_width(50.0)
                .resizable(false)
                .frame(bar_frame)
                .show(ctx, render_bar)
                .response
                .rect,
            ToolbarPosition::Right => egui::SidePanel::right("traco_top_bar")
                .exact_width(50.0)
                .resizable(false)
                .frame(bar_frame)
                .show(ctx, render_bar)
                .response
                .rect,
        };

        // Arraste estilo Photoshop: mostra zona de encaixe nas bordas; soltar no meio volta pro topo
        if ui_state.dragging_toolbar {
            let screen = ctx.screen_rect();
            let ptr = ctx.input(|i| i.pointer.interact_pos().or(i.pointer.hover_pos()));
            let edge_snap = 96.0;
            let hovered_edge = ptr.and_then(|p| {
                let d_top = (p.y - screen.top()).abs();
                let d_bot = (screen.bottom() - p.y).abs();
                let d_left = (p.x - screen.left()).abs();
                let d_right = (screen.right() - p.x).abs();
                let min_d = d_top.min(d_bot).min(d_left).min(d_right);
                if min_d > edge_snap {
                    None
                } else if min_d == d_top {
                    Some(ToolbarPosition::Top)
                } else if min_d == d_bot {
                    Some(ToolbarPosition::Bottom)
                } else if min_d == d_left {
                    Some(ToolbarPosition::Left)
                } else {
                    Some(ToolbarPosition::Right)
                }
            });

            let target = hovered_edge.unwrap_or(ToolbarPosition::Top);
            let preview_rect = match target {
                ToolbarPosition::Top => {
                    egui::Rect::from_min_max(screen.min, Pos2::new(screen.right(), screen.top() + 46.0))
                }
                ToolbarPosition::Bottom => egui::Rect::from_min_max(
                    Pos2::new(screen.left(), screen.bottom() - 46.0),
                    screen.max,
                ),
                ToolbarPosition::Left => {
                    egui::Rect::from_min_max(screen.min, Pos2::new(screen.left() + 50.0, screen.bottom()))
                }
                ToolbarPosition::Right => egui::Rect::from_min_max(
                    Pos2::new(screen.right() - 50.0, screen.top()),
                    screen.max,
                ),
            };

            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("toolbar_dock_preview"),
            ));
            painter.rect(
                preview_rect.shrink(4.0),
                8.0,
                Color32::from_rgba_unmultiplied(0x5B, 0x7C, 0xFF, 48),
                Stroke::new(2.0_f32, BRAND_INDIGO),
                egui::StrokeKind::Inside,
            );
            let hint_lbl = if hovered_edge.is_some() {
                format!("Soltar para fixar: {}", target.label())
            } else {
                "Soltar no meio retorna para o Topo".to_string()
            };
            painter.text(
                preview_rect.center(),
                egui::Align2::CENTER_CENTER,
                hint_lbl,
                font_medium(12.5),
                Color32::WHITE,
            );

            if ctx.input(|i| !i.pointer.any_down()) {
                ui_state.dragging_toolbar = false;
                if settings.toolbar_position != target {
                    settings.toolbar_position = target;
                    settings_changed = true;
                }
            }
        }
    }

    // 3) Canvas Central
    let mut toggle_eraser = false;
    let canvas_rect = egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            canvas.ui(ui, settings, pal.dark, effective_tone, &mut toggle_eraser)
        })
        .inner;

    // 3b) Sub-barra contextual parcial e flutuante com auto-recolher por proximidade do mouse
    if !ui_state.focus_mode && settings.show_sub_toolbar {
        let ptr = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos()));
        let sub_popover_open = matches!(
            ui_state.popover,
            ActivePopover::PenCalibration
                | ActivePopover::DashStyle
                | ActivePopover::ColorWheel
                | ActivePopover::Shapes
        );
        let near_toolbar = ptr
            .map(|p| toolbar_rect.expand(36.0).contains(p))
            .unwrap_or(false);
        let near_sub_bar = ptr
            .and_then(|p| ui_state.sub_bar_last_rect.map(|r| r.expand(32.0).contains(p)))
            .unwrap_or(false);
        let recently_switched = now_s < ui_state.sub_bar_reveal_until_s;
        let expanded = near_toolbar || near_sub_bar || sub_popover_open || recently_switched;

        let (anchor, offset) = match settings.toolbar_position {
            ToolbarPosition::Top => (egui::Align2::CENTER_TOP, [0.0, toolbar_rect.height() + 8.0]),
            ToolbarPosition::Bottom => (
                egui::Align2::CENTER_BOTTOM,
                [0.0, -(toolbar_rect.height() + 8.0)],
            ),
            ToolbarPosition::Left => (
                egui::Align2::LEFT_TOP,
                [toolbar_rect.width() + 10.0, 12.0],
            ),
            ToolbarPosition::Right => (
                egui::Align2::RIGHT_TOP,
                [-(toolbar_rect.width() + 10.0), 12.0],
            ),
        };

        if expanded {
            let area_resp = egui::Area::new(egui::Id::new("floating_sub_bar"))
                .anchor(anchor, offset)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(pal.sub_group_bg)
                        .stroke(Stroke::new(1.0_f32, pal.outline))
                        .corner_radius(10.0)
                        .inner_margin(egui::Margin::symmetric(10, 5))
                        .shadow(egui::Shadow {
                            offset: [0, 4],
                            blur: 14,
                            spread: 0,
                            color: Color32::from_black_alpha(55),
                        })
                        .show(ui, |ui| {
                            ui.horizontal_centered(|ui| {
                                draw_sub_bar_content(
                                    ui,
                                    canvas,
                                    ui_state,
                                    settings,
                                    pal,
                                    now_s,
                                    &mut settings_changed,
                                );
                            });
                        });
                });
            ui_state.sub_bar_last_rect = Some(area_resp.response.rect);
        } else {
            // Estado recolhido: alça discreta próxima à barra principal
            let tab_offset = match settings.toolbar_position {
                ToolbarPosition::Top => [0.0, toolbar_rect.height() + 3.0],
                ToolbarPosition::Bottom => [0.0, -(toolbar_rect.height() + 3.0)],
                ToolbarPosition::Left => [toolbar_rect.width() + 4.0, 14.0],
                ToolbarPosition::Right => [-(toolbar_rect.width() + 4.0), 14.0],
            };
            let tab_resp = egui::Area::new(egui::Id::new("floating_sub_bar_tab"))
                .anchor(anchor, tab_offset)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(42.0, 10.0), Sense::hover());
                    ui.painter().rect(
                        r,
                        5.0,
                        pal.sub_group_bg,
                        Stroke::new(1.0_f32, pal.outline),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().line_segment(
                        [
                            Pos2::new(r.center().x - 9.0, r.center().y),
                            Pos2::new(r.center().x + 9.0, r.center().y),
                        ],
                        Stroke::new(2.0_f32, pal.sub_fg_dim),
                    );
                    if resp.hovered() {
                        ui_state.sub_bar_reveal_until_s = now_s + 0.4;
                    }
                });
            ui_state.sub_bar_last_rect = Some(tab_resp.response.rect);
        }
    }

    if toggle_eraser {
        canvas.tool = match canvas.tool {
            ToolSelection::Eraser => ToolSelection::Pen(ui_state.active_pen),
            _ => ToolSelection::Eraser,
        };
    }

    // 4) Modo Tela Limpa: pílula flutuante no topo
    if ui_state.focus_mode {
        if ui_state.focus_minimized {
            egui::Area::new(egui::Id::new("focus_pill_min"))
                .anchor(egui::Align2::RIGHT_TOP, [-14.0, 12.0])
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(pal.top_bar)
                        .corner_radius(18.0)
                        .inner_margin(egui::Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            if top_bar_icon_btn(
                                ui,
                                Icon::for_pen(ui_state.active_pen),
                                "Expandir barra de ferramentas",
                                true,
                            ) {
                                ui_state.focus_minimized = false;
                            }
                        });
                });
        } else {
            egui::Area::new(egui::Id::new("focus_pill_full"))
                .anchor(egui::Align2::CENTER_TOP, [0.0, 10.0])
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(pal.top_bar)
                        .corner_radius(20.0)
                        .inner_margin(egui::Margin::symmetric(12, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if top_bar_icon_btn(ui, Icon::Undo, "Desfazer", false) {
                                    canvas.undo(now_s);
                                }
                                if top_bar_icon_btn(ui, Icon::Redo, "Refazer", false) {
                                    canvas.redo(now_s);
                                }
                                ui.separator();
                                for t in BarTool::ordered(&settings.bar_tools) {
                                    let active = is_bar_tool_active(t, canvas.tool);
                                    if top_bar_icon_btn(
                                        ui,
                                        t.icon(ui_state.active_pen),
                                        t.label(),
                                        active,
                                    ) {
                                        select_bar_tool(t, ui_state, settings, canvas, now_s);
                                    }
                                }
                                ui.separator();
                                let favs: Vec<u32> = settings.favorite_colors.iter().take(5).copied().collect();
                                for c in favs {
                                    let (r, resp) =
                                        ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                    ui.painter().circle_filled(r.center(), 8.0, argb_opaque_egui(c));
                                    if resp.clicked() {
                                        if canvas.tool == ToolSelection::Pen(PenType::Highlighter) {
                                            settings.set_pen_color(
                                                PenType::Highlighter,
                                                0x6600_0000 | (c & 0x00FF_FFFF),
                                            );
                                        } else {
                                            settings.set_pen_color(ui_state.active_pen, c);
                                        }
                                        settings_changed = true;
                                    }
                                }
                                ui.separator();
                                if ui
                                    .button(RichText::new("Ocultar").size(11.5).color(Color32::WHITE))
                                    .clicked()
                                {
                                    ui_state.focus_minimized = true;
                                }
                                if top_bar_icon_btn(
                                    ui,
                                    Icon::ExitFullscreen,
                                    "Sair da Tela Limpa (Esc/F11)",
                                    false,
                                ) {
                                    ui_state.focus_mode = false;
                                }
                            });
                        });
                });
        }
    }

    // 5) Menu Flutuante de Seleção (`LassoContextCallout`)
    if let Some(anchor) = canvas.selection_anchor() {
        let pos_x = (canvas_rect.left() + anchor.center_x - 190.0)
            .clamp(canvas_rect.left() + 8.0, (canvas_rect.right() - 390.0).max(8.0));
        let pos_y = if anchor.top_y > 60.0 {
            canvas_rect.top() + anchor.top_y - 54.0
        } else {
            canvas_rect.top() + anchor.bottom_y + 12.0
        };
        egui::Area::new(egui::Id::new("lasso_callout"))
            .fixed_pos(Pos2::new(pos_x, pos_y))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.surface)
                    .stroke(Stroke::new(1.0_f32, pal.outline))
                    .corner_radius(12.0)
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.small_button("Duplicar").clicked() {
                                canvas.duplicate_selection(now_s);
                            }
                            if ui.small_button("Copiar").clicked() {
                                canvas.copy_selection(now_s);
                            }
                            if ui.small_button("Frente").clicked() {
                                canvas.bring_selection_to_front(now_s);
                            }
                            if ui.small_button("Trás").clicked() {
                                canvas.send_selection_to_back(now_s);
                            }
                            if ui.small_button("90°").clicked() {
                                canvas.rotate_selection_90(now_s);
                            }
                            if ui.small_button("Espelhar").clicked() {
                                canvas.flip_selection_horizontal(now_s);
                            }
                            if !anchor.is_image && ui.small_button("Cor").clicked() {
                                ui_state.recolor_expanded = !ui_state.recolor_expanded;
                            }
                            if anchor.single_stroke && ui.small_button("Forma").clicked() {
                                canvas.snap_selection_to_shape(now_s);
                            }
                            if ui
                                .button(
                                    RichText::new("Excluir")
                                        .small()
                                        .color(Color32::from_rgb(0xEF, 0x44, 0x44)),
                                )
                                .clicked()
                            {
                                canvas.delete_selection(now_s);
                            }
                        });
                        if ui_state.recolor_expanded && !anchor.is_image {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                for &c in &settings.favorite_colors {
                                    let (r, resp) =
                                        ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                    ui.painter().circle_filled(r.center(), 8.0, argb_opaque_egui(c));
                                    if resp.clicked() {
                                        canvas.recolor_selection(c, now_s);
                                        ui_state.recolor_expanded = false;
                                    }
                                }
                            });
                        }
                    });
            });
    } else {
        ui_state.recolor_expanded = false;
    }

    // 6) Popovers ativos
    match ui_state.popover {
        ActivePopover::None => {}
        ActivePopover::PenCalibration => {
            show_pen_calibration_popover(ctx, ui_state, settings, canvas, &mut settings_changed);
        }
        ActivePopover::DashStyle => {
            show_dash_popover(ctx, ui_state, settings, canvas, &mut settings_changed);
        }
        ActivePopover::ColorWheel => {
            show_color_wheel_popover(ctx, ui_state, settings, canvas, &mut settings_changed);
        }
        ActivePopover::Shapes => {
            show_shapes_gallery_popover(ctx, ui_state, canvas);
        }
        ActivePopover::ScreenOptions => {
            show_screen_options_popover(
                ctx,
                notebook,
                repo,
                settings,
                canvas,
                ui_state,
                effective_tone,
                now_s,
                &mut settings_changed,
            );
        }
        ActivePopover::Customize => {
            show_customize_popover(ctx, ui_state, settings, &mut settings_changed);
        }
        ActivePopover::More => {
            if let Some(a) = show_more_popover(
                ctx,
                notebook,
                repo,
                settings,
                canvas,
                ui_state,
                now_s,
                &mut settings_changed,
            ) {
                action = a;
            }
        }
    }

    // 7) TimerBadge flutuante
    if settings.timer.show_floating_badge && settings.timer.is_active_or_paused() {
        let top_off = if ui_state.focus_mode { 54.0 } else { 98.0 };
        egui::Area::new(egui::Id::new("editor_timer_badge"))
            .anchor(egui::Align2::RIGHT_TOP, [-14.0, top_off])
            .show(ctx, |ui| {
                draw_timer_badge(
                    ui,
                    &mut settings.timer,
                    now_ms,
                    now_s,
                    pal.surface,
                    pal.on_surface,
                    pal.primary,
                );
            });
    }

    // 8) Pílula de Zoom flutuante (quando != 100%)
    if !canvas.viewport.is_fitted_width() {
        egui::Area::new(egui::Id::new("zoom_pill"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -16.0])
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.top_bar)
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        let txt = format!("{}%", canvas.viewport.zoom_percent());
                        if ui
                            .button(RichText::new(txt).color(Color32::WHITE).strong())
                            .on_hover_text("Clique para ajustar à largura (Ctrl+0)")
                            .clicked()
                        {
                            canvas.reset_zoom_to_fit(now_s);
                        }
                    });
            });
    }

    // 9) DiagnosticsOverlay
    if settings.show_diagnostics {
        let (snap, readout) = canvas.stats.snapshot();
        egui::Area::new(egui::Id::new("diagnostics_overlay"))
            .anchor(egui::Align2::LEFT_BOTTOM, [14.0, -14.0])
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 200))
                    .corner_radius(10.0)
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.set_width(320.0);
                        let fmt = |v: f32| {
                            if v.is_nan() {
                                "-".to_string()
                            } else {
                                format!("{v:.1}")
                            }
                        };
                        for line in [
                            format!("Motor: {}", readout.front_buffer),
                            format!("Caneta: {}", readout.stylus_devices),
                            format!(
                                "Pressão: {:.3} · Amostragem: {:.0} Hz",
                                readout.last_pressure, readout.sample_rate_hz
                            ),
                            format!(
                                "Latência p50 {} ms · p95 {} ms",
                                fmt(snap.lat_p50),
                                fmt(snap.lat_p95)
                            ),
                            format!(
                                "Quadro p50 {} ms · traços: {} · tiles: {}",
                                fmt(snap.frame_p50),
                                canvas.total_stroke_count(),
                                readout.tiles_rendered
                            ),
                        ] {
                            ui.label(
                                RichText::new(line)
                                    .monospace()
                                    .size(11.0)
                                    .color(Color32::WHITE),
                            );
                        }
                        if let Some(err) = readout.last_error {
                            ui.label(
                                RichText::new(format!("Erro: {err}"))
                                    .monospace()
                                    .size(11.0)
                                    .color(Color32::from_rgb(0xFF, 0x8A, 0x80)),
                            );
                        }
                    });
            });
    }

    // 10) Toast / Snackbar
    if let Some((msg, _)) = &canvas.toast {
        egui::Area::new(egui::Id::new("editor_toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -20.0])
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.top_bar)
                    .corner_radius(12.0)
                    .inner_margin(egui::Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).color(Color32::WHITE).size(13.0));
                    });
            });
    }

    if settings_changed {
        let _ = settings.save();
    }

    action
}

fn top_bar_icon_btn(ui: &mut egui::Ui, icon: Icon, tooltip: &str, active: bool) -> bool {
    flat_icon_button(
        ui,
        icon,
        tooltip,
        Vec2::new(32.0, 28.0),
        active,
        BRAND_INDIGO,
        Color32::from_white_alpha(20),
        Color32::from_rgb(0xB4, 0xBB, 0xC9),
        Color32::WHITE,
        7.0,
    )
    .clicked()
}

fn is_bar_tool_active(t: BarTool, sel: ToolSelection) -> bool {
    match (t, sel) {
        (BarTool::Pen, ToolSelection::Pen(p)) => p != PenType::Highlighter,
        (BarTool::Highlighter, ToolSelection::Pen(PenType::Highlighter)) => true,
        (BarTool::Eraser, ToolSelection::Eraser) => true,
        (BarTool::Lasso, ToolSelection::Select { .. }) => true,
        (BarTool::Shapes, ToolSelection::Shape(_)) => true,
        (BarTool::Text, ToolSelection::Text) => true,
        (BarTool::Image, ToolSelection::Image) => true,
        (BarTool::Laser, ToolSelection::Laser) => true,
        _ => false,
    }
}

fn select_bar_tool(
    t: BarTool,
    ui_state: &mut EditorUiState,
    settings: &AppSettings,
    canvas: &mut CanvasController,
    now_s: f64,
) {
    ui_state.popover = ActivePopover::None;
    canvas.commit_editing_text(now_s);
    match t {
        BarTool::Pen => canvas.tool = ToolSelection::Pen(ui_state.active_pen),
        BarTool::Highlighter => canvas.tool = ToolSelection::Pen(PenType::Highlighter),
        BarTool::Eraser => canvas.tool = ToolSelection::Eraser,
        BarTool::Lasso => {
            canvas.tool = ToolSelection::Select {
                rectangular: settings.rectangular_selection,
            };
        }
        BarTool::Shapes => canvas.tool = ToolSelection::Shape(ui_state.active_shape),
        BarTool::Text => canvas.tool = ToolSelection::Text,
        BarTool::Laser => canvas.tool = ToolSelection::Laser,
        BarTool::Image => {
            canvas.tool = ToolSelection::Image;
            pick_and_insert_image(canvas, now_s);
        }
    }
}

fn pick_and_insert_image(canvas: &mut CanvasController, now_s: f64) {
    if let Some(path) = rfd::FileDialog::new()
        .add_filter("Imagens", &["png", "jpg", "jpeg", "webp", "bmp"])
        .pick_file()
    {
        match canvas.insert_image_from_path(&path, now_s) {
            Ok(()) => canvas.show_toast("Imagem inserida", now_s),
            Err(e) => canvas.show_toast(e, now_s),
        }
    }
}

fn toggle_popover(cur: &mut ActivePopover, target: ActivePopover) {
    if *cur == target {
        *cur = ActivePopover::None;
    } else {
        *cur = target;
    }
}

/// Botão padronizado da sub-barra: ícone à esquerda e texto à direita, alinhados verticalmente em um único botão.
fn sub_bar_btn(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    active: bool,
    with_chevron: bool,
    primary_style: bool,
    pal: &Palette,
) -> egui::Response {
    let font = font_medium(12.5);
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        font,
        Color32::WHITE,
    );
    let icon_w = if icon.is_some() { 15.0 + 6.0 } else { 0.0 };
    let chev_w = if with_chevron { 6.0 + 9.0 } else { 0.0 };
    let pad_x = 10.0;
    let w = (pad_x * 2.0 + icon_w + galley.size().x + chev_w).ceil();
    let h = 28.0;

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let hovered = resp.hovered();

    let (fill, fg, border) = if primary_style {
        (
            if hovered {
                pal.primary.gamma_multiply(1.08)
            } else {
                pal.primary
            },
            pal.on_primary,
            Stroke::NONE,
        )
    } else if active {
        (
            pal.primary_container,
            pal.on_primary_container,
            Stroke::new(1.0_f32, pal.primary.gamma_multiply(0.5)),
        )
    } else if hovered {
        (pal.sub_active_slot, pal.sub_fg, Stroke::NONE)
    } else {
        (Color32::TRANSPARENT, pal.sub_fg, Stroke::NONE)
    };

    if fill != Color32::TRANSPARENT || border != Stroke::NONE {
        ui.painter()
            .rect(rect, 7.0, fill, border, egui::StrokeKind::Inside);
    }

    let mut x = rect.left() + pad_x;
    let cy = rect.center().y;
    if let Some(ic) = icon {
        let icon_rect = egui::Rect::from_center_size(Pos2::new(x + 7.5, cy), Vec2::splat(15.0));
        paint_icon(ui.painter(), icon_rect, ic, fg);
        x += 15.0 + 6.0;
    }

    ui.painter().text(
        Pos2::new(x, cy),
        egui::Align2::LEFT_CENTER,
        label,
        font_medium(12.5),
        fg,
    );
    x += galley.size().x;

    if with_chevron {
        paint_chevron_down(ui.painter(), Pos2::new(x + 10.0, cy + 0.5), 8.5, fg);
    }

    resp
}

#[allow(clippy::too_many_arguments)]
fn draw_sub_bar_content(
    ui: &mut egui::Ui,
    canvas: &mut CanvasController,
    ui_state: &mut EditorUiState,
    settings: &mut AppSettings,
    pal: &Palette,
    now_s: f64,
    changed: &mut bool,
) {
    match canvas.tool {
        ToolSelection::Pen(PenType::Highlighter) => {
            let _ = sub_bar_btn(
                ui,
                Some(Icon::Highlighter),
                "Marcador",
                true,
                false,
                false,
                pal,
            );
            ui.separator();
            let cal = settings.pen_cal(PenType::Highlighter);
            for (idx, w) in size_presets(PenType::Highlighter).iter().enumerate() {
                let active = (cal.width - *w).abs() < 4.0;
                let line_w = 2.0 + idx as f32 * 1.8;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
                if active {
                    ui.painter().rect_filled(rect, 7.0, pal.sub_active_slot);
                }
                let cy = rect.center().y;
                ui.painter().line_segment(
                    [Pos2::new(rect.left() + 6.0, cy), Pos2::new(rect.right() - 6.0, cy)],
                    Stroke::new(line_w, pal.sub_fg),
                );
                if resp.clicked() {
                    settings.pen_cal_mut(PenType::Highlighter).width = *w;
                    *changed = true;
                }
            }
            ui.separator();
            for &c in &HIGHLIGHTER_COLORS {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                let active = (cal.color & 0x00FF_FFFF) == (c & 0x00FF_FFFF);
                ui.painter().circle_filled(r.center(), 9.5, argb_opaque_egui(c));
                if active {
                    ui.painter()
                        .circle_stroke(r.center(), 11.5, Stroke::new(2.0_f32, pal.primary));
                }
                if resp.clicked() {
                    settings.set_pen_color(PenType::Highlighter, 0x6600_0000 | (c & 0x00FF_FFFF));
                    *changed = true;
                }
            }
            if icon_button(
                ui,
                Icon::ColorWheel,
                "Roda de cores",
                Vec2::splat(26.0),
                Color32::TRANSPARENT,
                pal.sub_fg,
                6.0,
            )
            .clicked()
            {
                toggle_popover(&mut ui_state.popover, ActivePopover::ColorWheel);
            }
        }
        ToolSelection::Pen(pen) => {
            if sub_bar_btn(
                ui,
                Some(Icon::for_pen(pen)),
                pen.short_label(),
                false,
                true,
                true,
                pal,
            )
            .clicked()
            {
                toggle_popover(&mut ui_state.popover, ActivePopover::PenCalibration);
            }
            ui.separator();
            let cal = settings.pen_cal(pen);
            for (idx, w) in size_presets(pen).iter().enumerate() {
                let active = (cal.width - *w).abs() < 0.8;
                let line_w = 1.6 + idx as f32 * 1.4;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
                if active {
                    ui.painter().rect_filled(rect, 7.0, pal.sub_active_slot);
                }
                let cy = rect.center().y;
                ui.painter().line_segment(
                    [Pos2::new(rect.left() + 6.0, cy), Pos2::new(rect.right() - 6.0, cy)],
                    Stroke::new(line_w, pal.sub_fg),
                );
                if resp.clicked() {
                    settings.pen_cal_mut(pen).width = *w;
                    *changed = true;
                }
            }
            let dash_icon = match cal.dash {
                1 => Icon::DashDashed,
                2 => Icon::DashDotted,
                _ => Icon::DashSolid,
            };
            if icon_button(
                ui,
                dash_icon,
                "Estilo do traço",
                Vec2::new(30.0, 26.0),
                pal.sub_active_slot,
                pal.sub_fg,
                6.0,
            )
            .clicked()
            {
                toggle_popover(&mut ui_state.popover, ActivePopover::DashStyle);
            }
            ui.separator();
            for i in 0..6.min(settings.favorite_colors.len()) {
                let c = settings.favorite_colors[i];
                let active = (cal.color & 0x00FF_FFFF) == (c & 0x00FF_FFFF);
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                ui.painter().circle_filled(rect.center(), 9.0, argb_opaque_egui(c));
                if active {
                    ui.painter()
                        .circle_stroke(rect.center(), 11.0, Stroke::new(1.8_f32, pal.primary));
                }
                if resp.clicked() {
                    if active {
                        toggle_popover(&mut ui_state.popover, ActivePopover::ColorWheel);
                    } else {
                        settings.set_pen_color(pen, c);
                        *changed = true;
                    }
                }
                if resp.secondary_clicked() {
                    settings.set_favorite_color(i, cal.color);
                    *changed = true;
                    canvas.show_toast("Cor salva nos favoritos", now_s);
                }
                resp.on_hover_text("Clique: selecionar · Clique direito: gravar cor atual aqui");
            }
            if icon_button(
                ui,
                Icon::ColorWheel,
                "Roda de cores",
                Vec2::splat(26.0),
                Color32::TRANSPARENT,
                pal.sub_fg,
                6.0,
            )
            .clicked()
            {
                toggle_popover(&mut ui_state.popover, ActivePopover::ColorWheel);
            }
        }
        ToolSelection::Eraser => {
            let mode = settings.eraser_mode();
            if sub_bar_btn(
                ui,
                Some(Icon::Eraser),
                "Traço inteiro",
                mode == EraserMode::Stroke,
                false,
                false,
                pal,
            )
            .clicked()
            {
                settings.set_eraser_mode(EraserMode::Stroke);
                *changed = true;
            }
            if sub_bar_btn(
                ui,
                None,
                "Precisão",
                mode == EraserMode::Precision,
                false,
                false,
                pal,
            )
            .clicked()
            {
                settings.set_eraser_mode(EraserMode::Precision);
                *changed = true;
            }
            ui.separator();
            for (idx, rad) in [18.0_f32, 42.0, 88.0].iter().enumerate() {
                let active = (settings.eraser_radius - *rad).abs() < 6.0;
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                if active {
                    ui.painter().rect_filled(rect, 6.0, pal.sub_active_slot);
                }
                ui.painter()
                    .circle_stroke(rect.center(), 4.0 + idx as f32 * 3.0, Stroke::new(1.5_f32, pal.sub_fg));
                if resp.clicked() {
                    settings.eraser_radius = *rad;
                    *changed = true;
                }
            }
            ui.separator();
            if ui.button("Limpar folha").clicked() {
                canvas.clear_current_page(now_s);
            }
        }
        ToolSelection::Shape(kind) => {
            for &k in ShapeKind::QUICK_BAR {
                let active = kind == k;
                let resp = egui::Frame::NONE
                    .fill(if active { pal.sub_active_slot } else { Color32::TRANSPARENT })
                    .corner_radius(6.0)
                    .inner_margin(3.0)
                    .show(ui, |ui| {
                        draw_shape_preview(ui, k, 18.0, pal.sub_fg);
                    })
                    .response
                    .interact(Sense::click())
                    .on_hover_text(k.label());
                if resp.clicked() {
                    ui_state.active_shape = k;
                    canvas.tool = ToolSelection::Shape(k);
                }
            }
            if sub_bar_btn(
                ui,
                Some(Icon::Shapes),
                "Catálogo",
                ui_state.popover == ActivePopover::Shapes,
                true,
                false,
                pal,
            )
            .clicked()
            {
                toggle_popover(&mut ui_state.popover, ActivePopover::Shapes);
            }
            ui.separator();
            let cal = settings.pen_cal(PenType::Fineliner);
            for (idx, w) in size_presets(PenType::Fineliner).iter().enumerate() {
                let active = (cal.width - *w).abs() < 0.8;
                let line_w = 1.6 + idx as f32 * 1.4;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
                if active {
                    ui.painter().rect_filled(rect, 7.0, pal.sub_active_slot);
                }
                let cy = rect.center().y;
                ui.painter().line_segment(
                    [Pos2::new(rect.left() + 6.0, cy), Pos2::new(rect.right() - 6.0, cy)],
                    Stroke::new(line_w, pal.sub_fg),
                );
                if resp.clicked() {
                    settings.pen_cal_mut(PenType::Fineliner).width = *w;
                    *changed = true;
                }
            }
            let dash_icon = match cal.dash {
                1 => Icon::DashDashed,
                2 => Icon::DashDotted,
                _ => Icon::DashSolid,
            };
            if icon_button(
                ui,
                dash_icon,
                "Estilo do traço",
                Vec2::new(30.0, 26.0),
                pal.sub_active_slot,
                pal.sub_fg,
                6.0,
            )
            .clicked()
            {
                toggle_popover(&mut ui_state.popover, ActivePopover::DashStyle);
            }
            ui.separator();
            for i in 0..5.min(settings.favorite_colors.len()) {
                let c = settings.favorite_colors[i];
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                ui.painter().circle_filled(rect.center(), 8.5, argb_opaque_egui(c));
                if (cal.color & 0x00FF_FFFF) == (c & 0x00FF_FFFF) {
                    ui.painter()
                        .circle_stroke(rect.center(), 10.5, Stroke::new(1.8_f32, pal.primary));
                }
                if resp.clicked() {
                    settings.set_pen_color(PenType::Fineliner, c);
                    *changed = true;
                }
            }
            if icon_button(
                ui,
                Icon::ColorWheel,
                "Roda de cores",
                Vec2::splat(26.0),
                Color32::TRANSPARENT,
                pal.sub_fg,
                6.0,
            )
            .clicked()
            {
                toggle_popover(&mut ui_state.popover, ActivePopover::ColorWheel);
            }
        }
        ToolSelection::Select { rectangular } => {
            if sub_bar_btn(
                ui,
                Some(Icon::Lasso),
                "Laço livre",
                !rectangular,
                false,
                false,
                pal,
            )
            .clicked()
            {
                settings.rectangular_selection = false;
                canvas.tool = ToolSelection::Select { rectangular: false };
                *changed = true;
            }
            if sub_bar_btn(
                ui,
                Some(Icon::LassoRect),
                "Seleção retangular",
                rectangular,
                false,
                false,
                pal,
            )
            .clicked()
            {
                settings.rectangular_selection = true;
                canvas.tool = ToolSelection::Select { rectangular: true };
                *changed = true;
            }
            if canvas.has_clipboard() {
                ui.separator();
                if sub_bar_btn(
                    ui,
                    Some(Icon::Paste),
                    "Colar na página",
                    false,
                    false,
                    false,
                    pal,
                )
                .clicked()
                {
                    canvas.paste_clipboard(now_s);
                }
            }
        }
        ToolSelection::Image => {
            if sub_bar_btn(
                ui,
                Some(Icon::Image),
                "Escolher imagem",
                false,
                false,
                true,
                pal,
            )
            .clicked()
            {
                pick_and_insert_image(canvas, now_s);
            }
            if canvas.has_clipboard()
                && sub_bar_btn(ui, Some(Icon::Paste), "Colar", false, false, false, pal).clicked()
            {
                canvas.paste_clipboard(now_s);
            }
        }
        ToolSelection::Text => {
            let _ = sub_bar_btn(ui, Some(Icon::Text), "Texto", true, false, false, pal);
            ui.separator();
            for (lbl, sz) in [
                ("Pequeno", 22.0_f32),
                ("Médio", 34.0_f32),
                ("Grande", 50.0_f32),
                ("Título", 68.0_f32),
            ] {
                let active = (canvas.text_font_size - sz).abs() < 4.0;
                if sub_bar_btn(ui, None, lbl, active, false, false, pal).clicked() {
                    canvas.text_font_size = sz;
                    if let Some(ed) = canvas.editing_text.as_mut() {
                        ed.font_size = sz;
                    }
                }
            }
            ui.separator();
            for &c in settings.favorite_colors.iter().take(6) {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                let active = (canvas.text_color & 0x00FF_FFFF) == (c & 0x00FF_FFFF);
                ui.painter().circle_filled(r.center(), 8.0, argb_opaque_egui(c));
                if active {
                    ui.painter()
                        .circle_stroke(r.center(), 10.0, Stroke::new(2.0_f32, pal.primary));
                }
                if resp.clicked() {
                    canvas.text_color = 0xFF00_0000 | (c & 0x00FF_FFFF);
                    if let Some(ed) = canvas.editing_text.as_mut() {
                        ed.color = canvas.text_color;
                    }
                }
            }
        }
        ToolSelection::Hand { move_mode } => {
            if sub_bar_btn(
                ui,
                Some(Icon::LassoRect),
                "Mover",
                move_mode,
                false,
                false,
                pal,
            )
            .clicked()
            {
                ui_state.hand_move_mode = true;
                canvas.tool = ToolSelection::Hand { move_mode: true };
            }
            if sub_bar_btn(
                ui,
                Some(Icon::Hand),
                "Mão",
                !move_mode,
                false,
                false,
                pal,
            )
            .clicked()
            {
                ui_state.hand_move_mode = false;
                canvas.clear_selection();
                canvas.tool = ToolSelection::Hand { move_mode: false };
            }
            ui.separator();
            let hint = if move_mode {
                "Arraste linhas, formas, textos ou imagens"
            } else {
                "Arraste para navegar pela folha"
            };
            ui.label(RichText::new(hint).size(11.5).color(pal.sub_fg_dim));
        }
        ToolSelection::Laser => {
            if sub_bar_btn(
                ui,
                Some(Icon::Laser),
                "Marcador",
                settings.laser_mode == LaserMode::Marker,
                false,
                false,
                pal,
            )
            .clicked()
            {
                settings.laser_mode = LaserMode::Marker;
                *changed = true;
            }
            if sub_bar_btn(
                ui,
                None,
                "Laser",
                settings.laser_mode == LaserMode::Glow,
                false,
                false,
                pal,
            )
            .clicked()
            {
                settings.laser_mode = LaserMode::Glow;
                *changed = true;
            }
            ui.separator();
            for (idx, &w) in LASER_WIDTH_PRESETS.iter().enumerate() {
                let active = (settings.laser_width_dp - w).abs() < 2.0;
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::click());
                if active {
                    ui.painter().rect_filled(r, 6.0, pal.sub_active_slot);
                }
                ui.painter()
                    .circle_filled(r.center(), 3.0 + idx as f32 * 2.0, pal.sub_fg);
                if resp.clicked() {
                    settings.laser_width_dp = w;
                    *changed = true;
                }
            }
            ui.separator();
            for &c in &LASER_COLORS {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                ui.painter().circle_filled(r.center(), 8.5, argb_opaque_egui(c));
                if settings.laser_color == c {
                    ui.painter()
                        .circle_stroke(r.center(), 10.5, Stroke::new(1.8_f32, pal.primary));
                }
                if resp.clicked() {
                    settings.laser_color = c;
                    *changed = true;
                }
            }
        }
    }
}

fn show_pen_calibration_popover(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    settings: &mut AppSettings,
    canvas: &mut CanvasController,
    changed: &mut bool,
) {
    let mut open = true;
    egui::Window::new(ui_state.active_pen.label())
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(356.0)
        .anchor(egui::Align2::CENTER_TOP, [0.0, 96.0])
        .show(ctx, |ui| {
            // Prévia senoidal ao vivo
            let (rect, _) = ui.allocate_exact_size(Vec2::new(330.0, 56.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, 8.0, Color32::from_rgb(0xFB, 0xF8, 0xF1));
            let cal = settings.pen_cal(ui_state.active_pen);
            let style = StrokeStyle {
                pen: ui_state.active_pen,
                color: cal.color,
                width: cal.width.clamp(1.5, 18.0),
                pressure_gamma: settings.gamma_for_pen(ui_state.active_pen),
                dash: cal.dash,
                tip_sharpness: cal.sharpness,
                tip_flatness: cal.flatness,
            };
            let n = 48;
            let xs: Vec<f32> = (0..n)
                .map(|i| rect.left() + 20.0 + (rect.width() - 40.0) * (i as f32 / (n - 1) as f32))
                .collect();
            let ys: Vec<f32> = (0..n)
                .map(|i| {
                    let u = i as f32 / (n - 1) as f32;
                    rect.center().y - (u * std::f32::consts::TAU).sin() * 14.0
                })
                .collect();
            let ps: Vec<f32> = (0..n)
                .map(|i| {
                    let u = i as f32 / (n - 1) as f32;
                    0.2 + 0.75 * (u * std::f32::consts::PI).sin()
                })
                .collect();
            let mut ws = Vec::new();
            StrokeWidth::compute(&style, &xs, &ys, &ps, n, &mut ws, false);
            let col = argb_opaque_egui(cal.color);
            for i in 0..(n - 1) {
                if cal.dash == 1 && (i / 3) % 2 == 1 {
                    continue;
                }
                if cal.dash == 2 && i % 3 != 0 {
                    continue;
                }
                ui.painter().line_segment(
                    [Pos2::new(xs[i], ys[i]), Pos2::new(xs[i + 1], ys[i + 1])],
                    Stroke::new((ws[i] * 0.75).max(1.0), col),
                );
            }

            ui.add_space(8.0);
            // 5 Canetas de escrita
            ui.horizontal(|ui| {
                for &p in PenType::WRITING_PENS {
                    if ui
                        .selectable_label(ui_state.active_pen == p, p.short_label())
                        .clicked()
                    {
                        ui_state.active_pen = p;
                        canvas.tool = ToolSelection::Pen(p);
                    }
                }
            });
            ui.separator();

            let pen = ui_state.active_pen;
            let mut c = settings.pen_cal(pen);
            let mut touched = false;

            ui.label(RichText::new(format!("NITIDEZ DA PONTA ({:.0}%)", c.sharpness * 100.0)).small());
            touched |= ui.add(egui::Slider::new(&mut c.sharpness, 0.0..=1.0).show_value(false)).changed();

            ui.label(RichText::new(format!("SENSIBILIDADE À PRESSÃO ({:.0}%)", c.sensitivity * 100.0)).small());
            touched |= ui.add(egui::Slider::new(&mut c.sensitivity, 0.0..=1.0).show_value(false)).changed();

            let flat_txt = if c.flatness < 0.05 {
                "Redonda".to_string()
            } else {
                format!("{:.0}%", c.flatness * 100.0)
            };
            ui.label(RichText::new(format!("ACHATAMENTO DA PENA ({flat_txt})")).small());
            touched |= ui.add(egui::Slider::new(&mut c.flatness, 0.0..=1.0).show_value(false)).changed();

            ui.label(RichText::new(format!("ESTABILIZAÇÃO DO TRAÇO ({:.0}%)", c.stabilization * 100.0)).small());
            if ui.add(egui::Slider::new(&mut c.stabilization, 0.0..=1.0).show_value(false)).changed() {
                settings.set_pen_stabilization(pen, c.stabilization);
                touched = true;
            }

            ui.label(RichText::new(format!("ESPESSURA FINA ({:.1} mm)", c.width)).small());
            touched |= ui.add(egui::Slider::new(&mut c.width, 1.5..=32.0).show_value(false)).changed();

            if touched {
                *settings.pen_cal_mut(pen) = c;
                *changed = true;
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Restaurar padrão").clicked() {
                    settings.reset_pen_calibration(pen);
                    *changed = true;
                }
                ui.separator();
                let dash = settings.pen_cal(pen).dash;
                for (d, lbl) in [(0u8, "Contínuo"), (1, "Tracejado"), (2, "Pontilhado")] {
                    if ui.selectable_label(dash == d, lbl).clicked() {
                        settings.pen_cal_mut(pen).dash = d;
                        *changed = true;
                    }
                }
            });
        });
    if !open {
        ui_state.popover = ActivePopover::None;
    }
}

fn show_dash_popover(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    settings: &mut AppSettings,
    canvas: &CanvasController,
    changed: &mut bool,
) {
    let mut open = true;
    let pen = match canvas.tool {
        ToolSelection::Pen(p) => p,
        _ => PenType::Fineliner,
    };
    egui::Window::new("Estilo do traço")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(220.0)
        .anchor(egui::Align2::CENTER_TOP, [0.0, 96.0])
        .show(ctx, |ui| {
            let cur = settings.pen_cal(pen).dash;
            for (d, lbl) in [
                (0u8, "───  Contínuo"),
                (1, "- - -  Tracejado"),
                (2, "· · ·  Pontilhado"),
            ] {
                if ui.selectable_label(cur == d, lbl).clicked() {
                    settings.pen_cal_mut(pen).dash = d;
                    *changed = true;
                    ui_state.popover = ActivePopover::None;
                }
            }
        });
    if !open {
        ui_state.popover = ActivePopover::None;
    }
}

fn show_color_wheel_popover(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    settings: &mut AppSettings,
    canvas: &CanvasController,
    changed: &mut bool,
) {
    let mut open = true;
    let target_pen = match canvas.tool {
        ToolSelection::Pen(p) => p,
        _ => PenType::Fineliner,
    };
    let cur_col = settings.pen_cal(target_pen).color;
    egui::Window::new("Cores")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(276.0)
        .anchor(egui::Align2::CENTER_TOP, [0.0, 96.0])
        .show(ctx, |ui| {
            let recent = settings.recent_colors.clone();
            if let Some(picked) = draw_color_wheel(ui, cur_col, &recent) {
                let final_col = if target_pen == PenType::Highlighter {
                    0x6600_0000 | (picked & 0x00FF_FFFF)
                } else {
                    picked
                };
                settings.set_pen_color(target_pen, final_col);
                *changed = true;
            }
        });
    if !open {
        ui_state.popover = ActivePopover::None;
    }
}

fn show_shapes_gallery_popover(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    canvas: &mut CanvasController,
) {
    let mut open = true;
    egui::Window::new("Formas Geométricas (53)")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(490.0)
        .default_height(380.0)
        .anchor(egui::Align2::CENTER_TOP, [0.0, 96.0])
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(ui_state.shape_group_filter == "Todas", "Todas")
                    .clicked()
                {
                    ui_state.shape_group_filter = "Todas".into();
                }
                for &g in ShapeKind::GROUPS {
                    if ui
                        .selectable_label(ui_state.shape_group_filter == g, g)
                        .clicked()
                    {
                        ui_state.shape_group_filter = g.into();
                    }
                }
            });

            // Controle de linhas × colunas para Tabela
            if ui_state.shape_group_filter == "Tabelas" || ui_state.active_shape == ShapeKind::Table {
                let (mut rows, mut cols) = ShapeFactory::table_size();
                ui.horizontal(|ui| {
                    ui.label("Tabela:");
                    ui.add(egui::DragValue::new(&mut rows).range(1..=20).prefix("Linhas: "));
                    ui.add(egui::DragValue::new(&mut cols).range(1..=12).prefix("Colunas: "));
                    ShapeFactory::set_table_size(rows, cols);
                });
            }

            ui.separator();
            let fg = ui.visuals().text_color();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let items: Vec<ShapeKind> = ShapeKind::ALL
                    .iter()
                    .copied()
                    .filter(|k| {
                        ui_state.shape_group_filter == "Todas"
                            || k.group() == ui_state.shape_group_filter
                    })
                    .collect();

                for chunk in items.chunks(6) {
                    ui.horizontal(|ui| {
                        for &k in chunk {
                            let active = ui_state.active_shape == k;
                            let resp = egui::Frame::NONE
                                .fill(if active {
                                    ui.visuals().selection.bg_fill.gamma_multiply(0.35)
                                } else {
                                    ui.visuals().widgets.inactive.bg_fill
                                })
                                .corner_radius(8.0)
                                .inner_margin(5.0)
                                .show(ui, |ui| {
                                    ui.set_width(66.0);
                                    ui.vertical_centered(|ui| {
                                        draw_shape_preview(ui, k, 28.0, fg);
                                        ui.label(RichText::new(k.label()).size(10.0));
                                    });
                                })
                                .response
                                .interact(Sense::click());
                            if resp.clicked() {
                                ui_state.active_shape = k;
                                canvas.tool = ToolSelection::Shape(k);
                                ui_state.popover = ActivePopover::None;
                            }
                        }
                    });
                    ui.add_space(4.0);
                }
            });
        });
    if !open {
        ui_state.popover = ActivePopover::None;
    }
}

#[allow(clippy::too_many_arguments)]
fn show_screen_options_popover(
    ctx: &egui::Context,
    notebook: &Notebook,
    repo: &mut LibraryRepository,
    settings: &mut AppSettings,
    canvas: &mut CanvasController,
    ui_state: &mut EditorUiState,
    effective_tone: i32,
    now_s: f64,
    changed: &mut bool,
) {
    let mut open = true;
    egui::Window::new("Página e Visualização")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(368.0)
        .anchor(egui::Align2::RIGHT_TOP, [-16.0, 96.0])
        .show(ctx, |ui| {
            let cur = canvas.current_page;
            let total = canvas.page_count().max(1);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Página {} de {total}", cur + 1)).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(cur + 1 < total, egui::Button::new("Próxima ›")).clicked() {
                        canvas.scroll_to_page(cur + 1);
                    }
                    if ui.add_enabled(cur > 0, egui::Button::new("‹ Anterior")).clicked() {
                        canvas.scroll_to_page(cur - 1);
                    }
                });
            });

            ui.separator();
            ui.horizontal(|ui| {
                ui.label(format!("Zoom ({}%)", canvas.viewport.zoom_percent()));
                if ui.button("−").clicked() {
                    canvas.zoom_by(1.0 / 1.25);
                }
                if ui.button("Ajustar 100%").clicked() {
                    canvas.reset_zoom_to_fit(now_s);
                }
                if ui.button("+").clicked() {
                    canvas.zoom_by(1.25);
                }
            });

            ui.separator();
            ui.label(RichText::new("Tom da folha").strong());
            ui.horizontal(|ui| {
                for (t, lbl) in [(0, "Branco"), (1, "Marfim"), (2, "Reciclado"), (3, "Escuro")] {
                    if ui.selectable_label(effective_tone == t, lbl).clicked() {
                        repo.set_paper_tone(&notebook.id, t);
                        settings.paper_tone = t;
                        *changed = true;
                    }
                }
            });

            let is_pdf_page = canvas
                .doc
                .as_ref()
                .and_then(|d| d.pages.get(cur))
                .map(|p| p.spec.is_pdf())
                .unwrap_or(false);
            if !is_pdf_page {
                ui.separator();
                ui.label(RichText::new("Modelo de pauta desta página").strong());
                let cur_paper = canvas
                    .doc
                    .as_ref()
                    .and_then(|d| d.pages.get(cur))
                    .map(|p| p.spec.paper)
                    .unwrap_or(PaperType::Blank);
                ui.horizontal_wrapped(|ui| {
                    for &pt in PaperType::ALL {
                        if ui.selectable_label(cur_paper == pt, pt.label()).clicked() {
                            if let Some(doc) = canvas.doc.as_mut() {
                                if let Some(pg) = doc.pages.get_mut(cur) {
                                    pg.spec.paper = pt;
                                }
                            }
                            repo.set_page_paper(&notebook.id, cur, pt);
                        }
                    }
                });
            }

            ui.separator();
            if ui.checkbox(&mut settings.paper_grain, "Textura do papel").changed() {
                *changed = true;
            }
        });
    if !open {
        ui_state.popover = ActivePopover::None;
    }
}

fn show_customize_popover(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    settings: &mut AppSettings,
    changed: &mut bool,
) {
    let mut open = true;
    egui::Window::new("Personalizar Ferramentas")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(310.0)
        .anchor(egui::Align2::RIGHT_TOP, [-16.0, 96.0])
        .show(ctx, |ui| {
            ui.label(RichText::new("Posição da barra de ferramentas").font(font_medium(12.5)));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for &pos in ToolbarPosition::ALL {
                    if ui
                        .selectable_label(settings.toolbar_position == pos, pos.label())
                        .clicked()
                    {
                        settings.toolbar_position = pos;
                        *changed = true;
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Você também pode arrastar a barra pelos 6 pontinhos.")
                    .size(11.0)
                    .weak(),
            );
            ui.separator();

            let mut active = BarTool::ordered(&settings.bar_tools);
            let mut reorder_op: Option<(usize, isize)> = None;
            let mut toggle_tool: Option<BarTool> = None;

            for (idx, &t) in active.iter().enumerate() {
                ui.horizontal(|ui| {
                    inline_icon(ui, t.icon(ui_state.active_pen), 16.0, ui.visuals().text_color());
                    ui.label(t.label());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut enabled = true;
                        if ui
                            .add_enabled(t != BarTool::Pen, egui::Checkbox::new(&mut enabled, ""))
                            .changed()
                        {
                            toggle_tool = Some(t);
                        }
                        if t != BarTool::Pen {
                            if ui
                                .add_enabled(idx + 1 < active.len(), egui::Button::new("↓"))
                                .clicked()
                            {
                                reorder_op = Some((idx, 1));
                            }
                            if ui.add_enabled(idx > 1, egui::Button::new("↑")).clicked() {
                                reorder_op = Some((idx, -1));
                            }
                        }
                    });
                });
            }

            for &t in BarTool::ALL {
                if active.contains(&t) {
                    continue;
                }
                ui.horizontal(|ui| {
                    inline_icon(ui, t.icon(ui_state.active_pen), 16.0, ui.visuals().weak_text_color());
                    ui.label(RichText::new(t.label()).weak());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut enabled = false;
                        if ui.checkbox(&mut enabled, "").changed() {
                            toggle_tool = Some(t);
                        }
                    });
                });
            }

            if let Some((idx, dir)) = reorder_op {
                let target = (idx as isize + dir) as usize;
                if target > 0 && target < active.len() {
                    active.swap(idx, target);
                    settings.bar_tools = active.iter().map(|t| t.id().to_string()).collect();
                    *changed = true;
                }
            }
            if let Some(t) = toggle_tool {
                if t != BarTool::Pen {
                    if let Some(pos) = active.iter().position(|&x| x == t) {
                        active.remove(pos);
                    } else {
                        active.push(t);
                    }
                    settings.bar_tools = active.iter().map(|t| t.id().to_string()).collect();
                    *changed = true;
                }
            }
        });
    if !open {
        ui_state.popover = ActivePopover::None;
    }
}

#[allow(clippy::too_many_arguments)]
fn show_more_popover(
    ctx: &egui::Context,
    notebook: &Notebook,
    repo: &LibraryRepository,
    settings: &mut AppSettings,
    canvas: &mut CanvasController,
    ui_state: &mut EditorUiState,
    now_s: f64,
    changed: &mut bool,
) -> Option<EditorAction> {
    let mut open = true;
    let mut act = None;
    egui::Window::new("Mais opções")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(270.0)
        .anchor(egui::Align2::RIGHT_TOP, [-16.0, 56.0])
        .show(ctx, |ui| {
            if ui.button("Personalizar barra de ferramentas…").clicked() {
                ui_state.popover = ActivePopover::Customize;
            }
            if ui.button("Inserir imagem na página…").clicked() {
                ui_state.popover = ActivePopover::None;
                pick_and_insert_image(canvas, now_s);
            }
            ui.separator();
            if ui.button("Exportar caderno em PDF…").clicked() {
                ui_state.popover = ActivePopover::None;
                trigger_export_pdf(notebook, repo, canvas, settings, now_s);
            }
            if ui.button("Exportar página atual em PNG…").clicked() {
                ui_state.popover = ActivePopover::None;
                trigger_export_png(notebook, repo, canvas, settings, now_s);
            }
            if ui.button("Limpar página atual").clicked() {
                ui_state.popover = ActivePopover::None;
                canvas.clear_current_page(now_s);
            }
            ui.separator();
            let sub_lbl = if settings.show_sub_toolbar {
                "Ocultar sub-barra"
            } else {
                "Mostrar sub-barra"
            };
            if ui.button(sub_lbl).clicked() {
                settings.show_sub_toolbar = !settings.show_sub_toolbar;
                *changed = true;
                ui_state.popover = ActivePopover::None;
            }
            let diag_lbl = if settings.show_diagnostics {
                "Ocultar diagnóstico técnico"
            } else {
                "Diagnóstico técnico"
            };
            if ui.button(diag_lbl).clicked() {
                settings.show_diagnostics = !settings.show_diagnostics;
                *changed = true;
                ui_state.popover = ActivePopover::None;
            }
            if ui.button("Configurações e Cronômetro…").clicked() {
                ui_state.popover = ActivePopover::None;
                act = Some(EditorAction::OpenSettings);
            }
        });
    if !open {
        ui_state.popover = ActivePopover::None;
    }
    act
}

fn trigger_export_pdf(
    notebook: &Notebook,
    repo: &LibraryRepository,
    canvas: &mut CanvasController,
    settings: &AppSettings,
    now_s: f64,
) {
    let default_name = format!("{}.pdf", notebook.title);
    let Some(out_path) = rfd::FileDialog::new()
        .set_file_name(&default_name)
        .add_filter("PDF", &["pdf"])
        .save_file()
    else {
        return;
    };
    let Some(doc) = &canvas.doc else { return };
    let specs: Vec<_> = doc.pages.iter().map(|p| p.spec).collect();
    let strokes: Vec<_> = doc.pages.iter().map(|p| p.snapshot.clone()).collect();
    let images: Vec<_> = doc.pages.iter().map(|p| p.images.clone()).collect();
    let pdf_path = repo.pdf_of(notebook);
    let nb_dir = repo.dir_of(&notebook.id);
    let tone = if notebook.paper_tone >= 0 {
        notebook.paper_tone
    } else {
        settings.paper_tone
    };
    let exp = Exporter {
        specs: &specs,
        strokes: &strokes,
        images: &images,
        pdf_file: pdf_path.as_deref(),
        notebook_dir: Some(&nb_dir),
        paper_tone: tone,
    };
    match exp.export_pdf(&out_path, 200.0) {
        Ok(()) => canvas.show_toast("PDF exportado com sucesso", now_s),
        Err(e) => canvas.show_toast(format!("Erro ao exportar PDF: {e}"), now_s),
    }
}

fn trigger_export_png(
    notebook: &Notebook,
    repo: &LibraryRepository,
    canvas: &mut CanvasController,
    settings: &AppSettings,
    now_s: f64,
) {
    let p_idx = canvas.current_page;
    let default_name = format!("{} - pág {}.png", notebook.title, p_idx + 1);
    let Some(out_path) = rfd::FileDialog::new()
        .set_file_name(&default_name)
        .add_filter("PNG", &["png"])
        .save_file()
    else {
        return;
    };
    let Some(doc) = &canvas.doc else { return };
    let specs: Vec<_> = doc.pages.iter().map(|p| p.spec).collect();
    let strokes: Vec<_> = doc.pages.iter().map(|p| p.snapshot.clone()).collect();
    let images: Vec<_> = doc.pages.iter().map(|p| p.images.clone()).collect();
    let pdf_path = repo.pdf_of(notebook);
    let nb_dir = repo.dir_of(&notebook.id);
    let tone = if notebook.paper_tone >= 0 {
        notebook.paper_tone
    } else {
        settings.paper_tone
    };
    let exp = Exporter {
        specs: &specs,
        strokes: &strokes,
        images: &images,
        pdf_file: pdf_path.as_deref(),
        notebook_dir: Some(&nb_dir),
        paper_tone: tone,
    };
    match exp.export_png(p_idx, &out_path, 1.25) {
        Ok(()) => canvas.show_toast("PNG exportado com sucesso", now_s),
        Err(e) => canvas.show_toast(format!("Erro ao exportar PNG: {e}"), now_s),
    }
}

#[allow(dead_code)]
fn _use_paper_painter() {
    let _ = PaperPainter::paper_color(0);
}
