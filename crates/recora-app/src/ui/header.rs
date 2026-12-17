//! Top Studio Header bar in sharp ArtCraft boxed aesthetic:
//! wordmark, boxed workspace tabs, project actions, live REC badge, theme toggle, stark Export CTA.

use crate::state::{ActiveWorkspace, RecoRaApp};
use crate::theme::{boxed_tab_button, primary_cta_button, secondary_box_button, status_badge};
use egui::{Margin, RichText, Rounding, Stroke, TopBottomPanel};
use recora_core::ThemePreference;
use std::sync::atomic::Ordering;

pub fn show_header(app: &mut RecoRaApp, ctx: &egui::Context) {
    let palette = app.palette;
    let frame = egui::Frame::none()
        .fill(palette.canvas_bg)
        .stroke(Stroke::new(1.0_f32, palette.hairline))
        .rounding(Rounding::same(0.0))
        .inner_margin(Margin::symmetric(14.0, 8.0));

    TopBottomPanel::top("recora_header")
        .frame(frame)
        .exact_height(48.0)
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                // Wordmark
                ui.label(
                    RichText::new("RECORA")
                        .strong()
                        .monospace()
                        .size(15.0)
                        .color(palette.text_primary),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("|")
                        .monospace()
                        .color(palette.hairline),
                );
                ui.add_space(4.0);

                // Boxed workspace tabs
                for (ws, label) in [
                    (ActiveWorkspace::Recorder, "Record"),
                    (ActiveWorkspace::Studio, "Studio"),
                    (ActiveWorkspace::Library, "Library"),
                ] {
                    if ui
                        .add(boxed_tab_button(label, app.workspace == ws, palette))
                        .clicked()
                    {
                        app.workspace = ws;
                    }
                }

                ui.add_space(8.0);
                ui.label(
                    RichText::new("|")
                        .monospace()
                        .color(palette.hairline),
                );
                ui.add_space(4.0);

                // Project actions
                if ui.add(secondary_box_button("Open", palette)).clicked() {
                    app.open_project_dialog();
                }
                if ui.add(secondary_box_button("Save", palette)).clicked() {
                    app.save_project(false);
                }
                if ui
                    .add_enabled(app.history.can_undo(), secondary_box_button("Undo", palette))
                    .clicked()
                {
                    app.undo();
                }
                if ui
                    .add_enabled(app.history.can_redo(), secondary_box_button("Redo", palette))
                    .clicked()
                {
                    app.redo();
                }

                ui.add_space(8.0);

                if app.capture.metrics.is_recording.load(Ordering::Relaxed) {
                    let secs = app.capture.elapsed_recording_ms() / 1000.0;
                    let rec_txt = format!(
                        "REC {:02}:{:02}",
                        (secs as u64) / 60,
                        (secs as u64) % 60
                    );
                    status_badge(
                        ui,
                        &rec_txt,
                        egui::Color32::from_rgb(48, 12, 14),
                        palette.index_red,
                    );
                } else if let Some((ref msg, ts)) = app.status_banner {
                    if ts.elapsed().as_secs() < 6 {
                        ui.label(
                            RichText::new(msg)
                                .monospace()
                                .size(11.0)
                                .color(palette.text_muted),
                        );
                    }
                }

                // Right-aligned primary CTA & theme switch
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(primary_cta_button("Export Video", palette)).clicked() {
                        app.refresh_ffmpeg_status();
                        app.show_export_modal = true;
                    }

                    let theme_label = match app.settings.theme {
                        ThemePreference::Dark => "Theme: Dark",
                        ThemePreference::Light => "Theme: Light",
                        ThemePreference::System => "Theme: Auto",
                    };
                    if ui.add(secondary_box_button(theme_label, palette)).clicked() {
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
