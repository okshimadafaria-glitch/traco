use std::path::Path;
use std::process::Command;

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use traco_core::diag::{prepare_logs_cache_dir, AppLogger};
use traco_core::library::default_app_logs_cache_dir;
use traco_core::settings::{format_clock, AppSettings, PenButtonAction, ThemeMode};

use crate::icons::{inline_icon, paint_icon, Icon};
use crate::theme::{font_bold, font_medium, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    Pen,
    Timer,
    Storage,
    Advanced,
}

impl SettingsTab {
    const ALL: &'static [Self] = &[
        Self::Appearance,
        Self::Pen,
        Self::Timer,
        Self::Storage,
        Self::Advanced,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Aparência",
            Self::Pen => "Caneta e Escrita",
            Self::Timer => "Cronômetro",
            Self::Storage => "Armazenamento",
            Self::Advanced => "Avançado",
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Appearance => "Aparência",
            Self::Pen => "Caneta e Escrita",
            Self::Timer => "Cronômetro de Aula",
            Self::Storage => "Armazenamento (Logs e Cache)",
            Self::Advanced => "Avançado",
        }
    }

    const fn icon(self) -> Icon {
        match self {
            Self::Appearance => Icon::ScreenView,
            Self::Pen => Icon::PenFountain,
            Self::Timer => Icon::Timer,
            Self::Storage => Icon::Folder,
            Self::Advanced => Icon::Settings,
        }
    }
}

pub struct SettingsUiState {
    pub active_tab: SettingsTab,
    /// Mensagem temporária de retorno ao alterar ou limpar a pasta de logs/cache: `(texto, is_error)`.
    pub storage_feedback: Option<(String, bool)>,
}

impl Default for SettingsUiState {
    fn default() -> Self {
        Self {
            active_tab: SettingsTab::Appearance,
            storage_feedback: None,
        }
    }
}

/// Janela de Configurações em 2 colunas (padrão desktop).
pub fn show_settings_dialog(
    ctx: &egui::Context,
    open: &mut bool,
    settings: &mut AppSettings,
    ui_state: &mut SettingsUiState,
    logger: &AppLogger,
    pal: &Palette,
    now_ms: u64,
) {
    if !*open {
        return;
    }
    let mut changed = false;
    let mut close_clicked = false;

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close_clicked = true;
    }

    egui::Window::new("Configurações")
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .default_width(720.0)
        .default_height(520.0)
        .min_width(600.0)
        .min_height(420.0)
        .frame(
            egui::Frame::NONE
                .fill(pal.surface)
                .stroke(Stroke::new(1.0_f32, pal.outline))
                .corner_radius(12.0),
        )
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let total_h = ui.available_height().max(420.0);
            ui.horizontal_top(|ui| {
                // Coluna esquerda: navegação de categorias
                egui::Frame::NONE
                    .fill(pal.background)
                    .corner_radius(egui::CornerRadius {
                        nw: 12,
                        sw: 12,
                        ne: 0,
                        se: 0,
                    })
                    .inner_margin(egui::Margin::symmetric(10, 14))
                    .show(ui, |ui| {
                        ui.set_width(176.0);
                        ui.set_min_height(total_h - 28.0);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new("Configurações")
                                        .font(font_bold(14.5))
                                        .color(pal.on_surface),
                                );
                            });
                            ui.add_space(12.0);
                            for &tab in SettingsTab::ALL {
                                if settings_nav_item(
                                    ui,
                                    ui_state.active_tab == tab,
                                    tab.icon(),
                                    tab.label(),
                                    pal,
                                ) {
                                    ui_state.active_tab = tab;
                                }
                                ui.add_space(2.0);
                            }
                        });
                    });

                // Linha divisória vertical 1px
                let sep_rect = ui.allocate_space(Vec2::new(1.0, total_h)).1;
                ui.painter().line_segment(
                    [
                        Pos2::new(sep_rect.center().x, sep_rect.top()),
                        Pos2::new(sep_rect.center().x, sep_rect.bottom()),
                    ],
                    Stroke::new(1.0_f32, pal.outline_variant),
                );

                // Coluna direita: cabeçalho + conteúdo da categoria
                ui.vertical(|ui| {
                    ui.set_min_height(total_h);
                    egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(20, 12))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(ui_state.active_tab.title())
                                        .font(font_bold(15.0))
                                        .color(pal.on_surface),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("Concluir").clicked() {
                                            close_clicked = true;
                                        }
                                    },
                                );
                            });
                        });

                    let hline = ui.allocate_space(Vec2::new(ui.available_width(), 1.0)).1;
                    ui.painter().line_segment(
                        [
                            Pos2::new(hline.left(), hline.center().y),
                            Pos2::new(hline.right(), hline.center().y),
                        ],
                        Stroke::new(1.0_f32, pal.outline_variant),
                    );

                    egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(20, 16))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("settings_content_scroll")
                                .show(ui, |ui| match ui_state.active_tab {
                                    SettingsTab::Appearance => {
                                        show_appearance_tab(ui, settings, pal, &mut changed);
                                    }
                                    SettingsTab::Pen => {
                                        show_pen_tab(ui, settings, pal, &mut changed);
                                    }
                                    SettingsTab::Timer => {
                                        show_timer_tab(ui, settings, pal, now_ms);
                                    }
                                    SettingsTab::Storage => {
                                        show_storage_tab(
                                            ui,
                                            settings,
                                            ui_state,
                                            logger,
                                            pal,
                                            &mut changed,
                                        );
                                    }
                                    SettingsTab::Advanced => {
                                        show_advanced_tab(ui, settings, pal, &mut changed);
                                    }
                                });
                        });
                });
            });
        });

    if changed {
        let _ = settings.save();
    }
    if close_clicked {
        *open = false;
    }
}

fn settings_nav_item(
    ui: &mut egui::Ui,
    selected: bool,
    icon: Icon,
    label: &str,
    pal: &Palette,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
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
        Vec2::splat(14.5),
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
    resp.clicked()
}

fn show_appearance_tab(
    ui: &mut egui::Ui,
    settings: &mut AppSettings,
    pal: &Palette,
    changed: &mut bool,
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("Tema do aplicativo").font(font_medium(13.0)));
            ui.label(
                RichText::new("Alterna entre modo claro, escuro ou do sistema")
                    .size(11.5)
                    .color(pal.on_surface_variant),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            for &m in ThemeMode::ALL.iter().rev() {
                if ui.selectable_label(settings.theme == m, m.label()).clicked() {
                    settings.theme = m;
                    *changed = true;
                }
            }
        });
    });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(10.0);

    if ui
        .checkbox(
            &mut settings.show_sub_toolbar,
            "Mostrar sub-barra contextual no editor",
        )
        .on_hover_text("Mantém cores, espessuras e opções da ferramenta abaixo da barra principal.")
        .changed()
    {
        *changed = true;
    }
}

fn show_pen_tab(
    ui: &mut egui::Ui,
    settings: &mut AppSettings,
    pal: &Palette,
    changed: &mut bool,
) {
    if ui
        .checkbox(
            &mut settings.shape_hold,
            "Rabiscar e segurar para virar forma geométrica",
        )
        .changed()
    {
        *changed = true;
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Tempo parado para virar forma:").size(12.5));
        if ui
            .add(egui::Slider::new(&mut settings.shape_hold_ms, 300..=1100).suffix(" ms"))
            .changed()
        {
            *changed = true;
        }
    });
    ui.add_space(8.0);
    if ui
        .checkbox(&mut settings.prediction, "Previsão de movimento da ponta")
        .changed()
    {
        *changed = true;
    }

    ui.add_space(12.0);
    ui.separator();
    ui.add_space(10.0);

    ui.label(
        RichText::new("Botão lateral da caneta (ou botão direito durante o traço)")
            .font(font_medium(12.5))
            .color(pal.on_surface),
    );
    ui.add_space(4.0);
    for &act in PenButtonAction::ALL {
        if ui
            .radio_value(&mut settings.pen_button, act, act.label())
            .changed()
        {
            *changed = true;
        }
    }
}

fn show_timer_tab(
    ui: &mut egui::Ui,
    settings: &mut AppSettings,
    pal: &Palette,
    now_ms: u64,
) {
    egui::Frame::NONE
        .fill(pal.background)
        .stroke(Stroke::new(1.0_f32, pal.outline_variant))
        .corner_radius(10.0)
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                inline_icon(ui, Icon::Timer, 15.0, pal.primary);
                ui.label(RichText::new("Modo de contagem").font(font_medium(13.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .selectable_label(!settings.timer.is_countdown, "Progressivo")
                        .clicked()
                    {
                        settings.timer.set_mode(false);
                    }
                    if ui
                        .selectable_label(settings.timer.is_countdown, "Regressivo")
                        .clicked()
                    {
                        settings.timer.set_mode(true);
                    }
                });
            });

            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                let clock_color = if settings.timer.is_finished() {
                    Color32::from_rgb(0xE5, 0x48, 0x4D)
                } else {
                    pal.on_surface
                };
                ui.label(
                    RichText::new(format_clock(settings.timer.display_seconds()))
                        .monospace()
                        .strong()
                        .size(38.0)
                        .color(clock_color),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(110.0);
                    if settings.timer.is_countdown && !settings.timer.running {
                        if ui.button("−1m").clicked() {
                            settings.timer.adjust_seconds(-60);
                        }
                    }
                    let toggle_lbl = if settings.timer.running {
                        "Pausar"
                    } else {
                        "Iniciar"
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(toggle_lbl)
                                    .font(font_medium(13.0))
                                    .color(pal.on_primary),
                            )
                            .fill(pal.primary)
                            .stroke(Stroke::NONE),
                        )
                        .clicked()
                    {
                        settings.timer.toggle(now_ms);
                    }
                    if ui.button("Zerar").clicked() {
                        settings.timer.reset();
                    }
                    if settings.timer.is_countdown && !settings.timer.running {
                        if ui.button("+1m").clicked() {
                            settings.timer.adjust_seconds(60);
                        }
                    }
                });
            });

            if settings.timer.is_countdown {
                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    for m in [1, 3, 5, 10, 15, 25, 45] {
                        let active = settings.timer.duration_sec == m * 60;
                        if ui.selectable_label(active, format!("{m} min")).clicked() {
                            settings.timer.set_preset_minutes(m);
                        }
                    }
                });
            }
        });

    ui.add_space(12.0);
    ui.checkbox(
        &mut settings.timer.show_floating_badge,
        "Mostrar visor discreto na folha quando ativo",
    )
    .on_hover_text("Clique no visor para pausar/retomar e clique direito para zerar.");
    ui.add_space(4.0);
    ui.checkbox(
        &mut settings.timer.beep_on_finish,
        "Aviso sonoro ao encerrar contagem",
    );
}

fn show_storage_tab(
    ui: &mut egui::Ui,
    settings: &mut AppSettings,
    ui_state: &mut SettingsUiState,
    logger: &AppLogger,
    pal: &Palette,
    changed: &mut bool,
) {
    let current_dir = settings.resolved_logs_cache_dir();
    let is_custom = settings.has_custom_logs_cache_dir();

    egui::Frame::NONE
        .fill(pal.background)
        .stroke(Stroke::new(1.0_f32, pal.outline_variant))
        .corner_radius(10.0)
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                inline_icon(ui, Icon::Folder, 15.0, pal.primary);
                ui.label(RichText::new("Pasta de logs e cache").font(font_medium(13.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (badge, color) = if is_custom {
                        ("Personalizada", pal.primary)
                    } else {
                        ("Padrão", pal.on_surface_variant)
                    };
                    ui.label(RichText::new(badge).font(font_medium(11.5)).color(color));
                });
            });

            ui.add_space(8.0);
            egui::Frame::NONE
                .fill(pal.surface)
                .stroke(Stroke::new(1.0_f32, pal.outline_variant))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(current_dir.display().to_string())
                            .monospace()
                            .size(11.5)
                            .color(pal.on_surface),
                    );
                });

            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Subpastas utilizadas: logs/ (registros do app) e cache/ (arquivos temporários).",
                )
                .size(11.5)
                .color(pal.on_surface_variant),
            );
            ui.add_space(12.0);

            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Alterar pasta...")
                                .font(font_medium(12.5))
                                .color(pal.on_primary),
                        )
                        .fill(pal.primary)
                        .stroke(Stroke::NONE),
                    )
                    .clicked()
                {
                    let mut dialog =
                        rfd::FileDialog::new().set_title("Selecionar pasta para logs e cache");
                    if current_dir.exists() {
                        dialog = dialog.set_directory(&current_dir);
                    }
                    if let Some(chosen) = dialog.pick_folder() {
                        match logger.set_base_dir(chosen.clone()) {
                            Ok(()) => {
                                settings.set_logs_cache_dir(Some(chosen));
                                *changed = true;
                                ui_state.storage_feedback = Some((
                                    "Pasta de logs e cache atualizada.".to_string(),
                                    false,
                                ));
                            }
                            Err(e) => {
                                ui_state.storage_feedback = Some((
                                    format!("Não foi possível usar esta pasta: {e}"),
                                    true,
                                ));
                            }
                        }
                    }
                }

                if ui
                    .add_enabled(is_custom, egui::Button::new("Restaurar padrão"))
                    .clicked()
                {
                    let default_dir = default_app_logs_cache_dir();
                    match logger.set_base_dir(default_dir) {
                        Ok(()) => {
                            settings.set_logs_cache_dir(None);
                            *changed = true;
                            ui_state.storage_feedback =
                                Some(("Pasta padrão restaurada.".to_string(), false));
                        }
                        Err(e) => {
                            ui_state.storage_feedback = Some((
                                format!("Falha ao restaurar pasta padrão: {e}"),
                                true,
                            ));
                        }
                    }
                }

                if ui.button("Abrir pasta").clicked() {
                    let _ = prepare_logs_cache_dir(&current_dir);
                    if let Err(e) = open_folder_in_os(&current_dir) {
                        ui_state.storage_feedback = Some((
                            format!("Não foi possível abrir a pasta: {e}"),
                            true,
                        ));
                    }
                }

                if ui.button("Limpar cache").clicked() {
                    match logger.clear_cache() {
                        Ok(0) => {
                            ui_state.storage_feedback =
                                Some(("A pasta de cache já está vazia.".to_string(), false));
                        }
                        Ok(n) => {
                            ui_state.storage_feedback = Some((
                                format!("Cache limpo ({n} item(ns) removido(s))."),
                                false,
                            ));
                        }
                        Err(e) => {
                            ui_state.storage_feedback =
                                Some((format!("Erro ao limpar cache: {e}"), true));
                        }
                    }
                }
            });

            if let Some((msg, is_error)) = &ui_state.storage_feedback {
                ui.add_space(8.0);
                let msg_color = if *is_error {
                    Color32::from_rgb(0xE5, 0x48, 0x4D)
                } else {
                    pal.primary
                };
                ui.label(RichText::new(msg).size(12.0).color(msg_color));
            }
        });
}

fn show_advanced_tab(
    ui: &mut egui::Ui,
    settings: &mut AppSettings,
    pal: &Palette,
    changed: &mut bool,
) {
    if ui
        .checkbox(
            &mut settings.show_diagnostics,
            "Painel de diagnóstico técnico",
        )
        .changed()
    {
        *changed = true;
    }
    ui.label(
        RichText::new(
            "Exibe taxa de amostragem (Hz), pressão, latência e tempos de quadro sobre o canvas.",
        )
        .size(12.0)
        .color(pal.on_surface_variant),
    );
}

fn open_folder_in_os(path: &Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer").arg(path).spawn()?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(path).spawn()?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(path).spawn()?;
        Ok(())
    }
}
