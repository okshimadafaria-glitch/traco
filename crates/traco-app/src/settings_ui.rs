use eframe::egui::{self, Color32, RichText};
use traco_core::settings::{
    format_clock, AppSettings, FingerMode, PenButtonAction, ThemeMode,
};

use crate::icons::{inline_icon, Icon};
use crate::theme::Palette;

/// Diálogo completo de Configurações e Cronômetro de Aula, espelhando `SettingsDialog.kt`.
pub fn show_settings_dialog(
    ctx: &egui::Context,
    open: &mut bool,
    settings: &mut AppSettings,
    pal: &Palette,
    now_ms: u64,
) {
    if !*open {
        return;
    }
    let mut changed = false;
    let mut close_clicked = false;

    egui::Window::new("Configurações")
        .collapsible(false)
        .resizable(true)
        .default_width(580.0)
        .default_height(640.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Configurações");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Concluir").clicked() {
                        close_clicked = true;
                    }
                });
            });
            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                // 1) Cronômetro para Dinâmicas de Aula
                egui::Frame::NONE
                    .fill(pal.surface_variant)
                    .corner_radius(14.0)
                    .inner_margin(14.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            inline_icon(ui, Icon::Timer, 16.0, pal.primary);
                            ui.label(
                                RichText::new("Cronômetro para Dinâmicas de Aula")
                                    .strong()
                                    .size(14.0),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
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
                                },
                            );
                        });

                        ui.add_space(6.0);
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
                                    .size(36.0)
                                    .color(clock_color),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.add_space(120.0);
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
                                if ui.button(RichText::new(toggle_lbl).strong()).clicked() {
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
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                for m in [1, 3, 5, 10, 15, 25, 45] {
                                    let active = settings.timer.duration_sec == m * 60;
                                    if ui.selectable_label(active, format!("{m} min")).clicked() {
                                        settings.timer.set_preset_minutes(m);
                                    }
                                }
                            });
                        }

                        ui.add_space(6.0);
                        ui.checkbox(
                            &mut settings.timer.show_floating_badge,
                            "Mostrar visor discreto na folha quando ativo",
                        )
                        .on_hover_text(
                            "Clique no visor para pausar/retomar e clique direito para zerar.",
                        );
                        ui.checkbox(
                            &mut settings.timer.beep_on_finish,
                            "Aviso sonoro ao encerrar contagem",
                        );
                    });

                ui.add_space(14.0);

                // 2) Aparência
                ui.label(RichText::new("Aparência").strong().size(15.0));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Tema do aplicativo:");
                    for &m in ThemeMode::ALL {
                        if ui
                            .selectable_label(settings.theme == m, m.label())
                            .clicked()
                        {
                            settings.theme = m;
                            changed = true;
                        }
                    }
                });
                if ui
                    .checkbox(
                        &mut settings.show_sub_toolbar,
                        "Mostrar sub-barra contextual",
                    )
                    .on_hover_text(
                        "Mantém a barra secundária enxuta fixa abaixo da barra principal.",
                    )
                    .changed()
                {
                    changed = true;
                }
                if ui
                    .checkbox(
                        &mut settings.keep_screen_on,
                        "Manter tela acesa no caderno",
                    )
                    .changed()
                {
                    changed = true;
                }

                ui.add_space(12.0);
                ui.separator();

                // 3) Caneta e Escrita
                ui.label(RichText::new("Caneta e Escrita").strong().size(15.0));
                ui.add_space(4.0);
                if ui
                    .checkbox(
                        &mut settings.shape_hold,
                        "Rabiscar e segurar para virar forma geométrica",
                    )
                    .changed()
                {
                    changed = true;
                }
                ui.horizontal(|ui| {
                    ui.label("Tempo parado para virar forma:");
                    if ui
                        .add(
                            egui::Slider::new(&mut settings.shape_hold_ms, 300..=1100)
                                .suffix(" ms"),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                });
                if ui
                    .checkbox(
                        &mut settings.prediction,
                        "Previsão de movimento da ponta",
                    )
                    .changed()
                {
                    changed = true;
                }
                ui.label(RichText::new("Botão lateral da caneta (ou botão direito durante traço):").small());
                for &act in PenButtonAction::ALL {
                    if ui
                        .radio_value(&mut settings.pen_button, act, act.label())
                        .changed()
                    {
                        changed = true;
                    }
                }

                ui.add_space(12.0);
                ui.separator();

                // 4) Toque, Dedo e Palma
                ui.label(RichText::new("Toque, Dedo e Palma").strong().size(15.0));
                ui.add_space(4.0);
                if ui
                    .checkbox(&mut settings.finger_draw_enabled, "Escrever com 1 dedo (touchscreen)")
                    .changed()
                {
                    changed = true;
                }
                for &fm in FingerMode::ALL {
                    if ui
                        .radio_value(&mut settings.finger_mode, fm, format!("{} — {}", fm.label(), fm.hint()))
                        .changed()
                    {
                        changed = true;
                    }
                }
                if ui
                    .checkbox(&mut settings.palm_rejection, "Rejeição inteligente de palma")
                    .changed()
                {
                    changed = true;
                }
                ui.horizontal(|ui| {
                    ui.label("Diâmetro de palma:");
                    if ui
                        .add(egui::Slider::new(&mut settings.palm_size_mm, 10.0..=32.0).suffix(" mm"))
                        .changed()
                    {
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Janela após caneta:");
                    if ui
                        .add(
                            egui::Slider::new(&mut settings.palm_window_ms, 0..=700).suffix(" ms"),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                });
                if ui
                    .checkbox(
                        &mut settings.two_finger_tap_undo,
                        "Toque rápido com 2 dedos desfaz (3 dedos refaz)",
                    )
                    .changed()
                {
                    changed = true;
                }

                ui.add_space(12.0);
                ui.separator();

                // 5) Avançado
                ui.label(RichText::new("Avançado").strong().size(15.0));
                if ui
                    .checkbox(
                        &mut settings.show_diagnostics,
                        "Painel de diagnóstico técnico",
                    )
                    .on_hover_text(
                        "Exibe taxa de amostragem (Hz), pressão e tempos de quadro na tela.",
                    )
                    .changed()
                {
                    changed = true;
                }
            });
        });

    if changed {
        let _ = settings.save();
    }
    if close_clicked {
        *open = false;
    }
}
