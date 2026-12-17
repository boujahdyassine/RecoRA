//! Top Studio Header bar: workspace switcher, project open/save, undo/redo, theme toggle, Export CTA.

use crate::state::{ActiveWorkspace, RecoRaApp};
use egui::{Color32, RichText, TopBottomPanel};
use recora_core::ThemePreference;
use std::sync::atomic::Ordering;

pub fn show_header(app: &mut RecoRaApp, ctx: &egui::Context) {
    let palette = app.palette;
    TopBottomPanel::top("recora_header")
        .exact_height(48.0)
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;

                ui.label(
                    RichText::new("RecoRA")
                        .strong()
                        .size(16.0)
                        .color(palette.text_primary),
                );
                ui.separator();

                ui.selectable_value(&mut app.workspace, ActiveWorkspace::Recorder, "Record");
                ui.selectable_value(&mut app.workspace, ActiveWorkspace::Studio, "Editor");
                ui.selectable_value(&mut app.workspace, ActiveWorkspace::Library, "Library");

                ui.separator();

                if ui.button("Open...").clicked() {
                    app.open_project_dialog();
                }
                if ui.button("Save").clicked() {
                    app.save_project(false);
                }
                if ui.add_enabled(app.history.can_undo(), egui::Button::new("Undo")).clicked() {
                    app.undo();
                }
                if ui.add_enabled(app.history.can_redo(), egui::Button::new("Redo")).clicked() {
                    app.redo();
                }

                if app.capture.metrics.is_recording.load(Ordering::Relaxed) {
                    let secs = app.capture.elapsed_recording_ms() / 1000.0;
                    ui.label(
                        RichText::new(format!("REC {:02}:{:02}", (secs as u64) / 60, (secs as u64) % 60))
                            .strong()
                            .color(palette.danger),
                    );
                } else if let Some((ref msg, ts)) = app.status_banner {
                    if ts.elapsed().as_secs() < 5 {
                        ui.label(RichText::new(msg).small().color(palette.text_muted));
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let export_btn = egui::Button::new(
                        RichText::new("Export").strong().color(Color32::WHITE),
                    )
                    .fill(palette.accent);
                    if ui.add(export_btn).clicked() {
                        app.show_export_modal = true;
                    }

                    let theme_label = match app.settings.theme {
                        ThemePreference::Dark => "Theme: Dark",
                        ThemePreference::Light => "Theme: Light",
                        ThemePreference::System => "Theme: System",
                    };
                    if ui.button(theme_label).clicked() {
                        app.settings.theme = match app.settings.theme {
                            ThemePreference::Dark => ThemePreference::Light,
                            ThemePreference::Light => ThemePreference::System,
                            ThemePreference::System => ThemePreference::Dark,
                        };
                        let _ = app.settings.save();
                    }
                });
            });
        });
}
