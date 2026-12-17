//! Local Recordings & .recordly Project Library Dashboard.

use crate::state::RecoRaApp;
use egui::{CentralPanel, RichText, Rounding, ScrollArea, Stroke};
use recora_core::RecordingLibrary;

pub fn show_library_workspace(app: &mut RecoRaApp, ctx: &egui::Context) {
    let palette = app.palette;
    let mut path_to_open = None;

    CentralPanel::default().show(ctx, |ui| {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.heading("Recordings & Projects Library");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Refresh Folder").clicked() {
                    app.library = RecordingLibrary::scan_directory(
                        &app.settings.recording.default_recordings_dir,
                    );
                }
                if ui.button("Open File...").clicked() {
                    app.open_project_dialog();
                }
                ui.add(
                    egui::TextEdit::singleline(&mut app.library_search)
                        .hint_text("Filter recordings..."),
                );
            });
        });
        ui.label(
            RichText::new(format!(
                "Directory: {}",
                app.settings.recording.default_recordings_dir.display()
            ))
            .small()
            .color(palette.text_muted),
        );
        ui.add_space(10.0);

        let query = app.library_search.to_ascii_lowercase();
        let filtered: Vec<_> = app
            .library
            .entries
            .iter()
            .filter(|e| query.is_empty() || e.title.to_ascii_lowercase().contains(&query))
            .cloned()
            .collect();

        if filtered.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(64.0);
                ui.label(RichText::new("No local recordings or .recordly projects found yet.").size(15.0));
                ui.label(
                    RichText::new("Start a recording or open an existing .recordly file to begin editing.")
                        .color(palette.text_muted),
                );
            });
        } else {
            ScrollArea::vertical().show(ui, |ui| {
                for entry in filtered {
                    egui::Frame::none()
                        .fill(palette.panel_bg)
                        .stroke(Stroke::new(1.0_f32, palette.hairline))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(12.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&entry.title).strong());
                                    ui.label(
                                        RichText::new(format!(
                                            "{:.2} MB · {}",
                                            entry.file_size_bytes as f64 / (1024.0 * 1024.0),
                                            entry.video_path.display()
                                        ))
                                        .small()
                                        .color(palette.text_muted),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("Open in Studio").clicked() {
                                            path_to_open = Some(
                                                entry
                                                    .project_path
                                                    .clone()
                                                    .unwrap_or_else(|| entry.video_path.clone()),
                                            );
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(6.0);
                }
            });
        }
    });

    if let Some(p) = path_to_open {
        app.load_path(p);
    }
}
