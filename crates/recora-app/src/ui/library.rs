//! Local Recordings & .recordly Project Library Dashboard in ArtCraft Launcher card-grid style.

use crate::state::RecoRaApp;
use crate::theme::{boxed_frame, primary_cta_button, secondary_box_button, status_badge};
use egui::{CentralPanel, Margin, RichText, Rounding, ScrollArea, Stroke, Vec2};
use recora_core::RecordingLibrary;

pub fn show_library_workspace(app: &mut RecoRaApp, ctx: &egui::Context) {
    let palette = app.palette;
    let mut path_to_open = None;

    let panel_frame = egui::Frame::none()
        .fill(palette.canvas_bg)
        .inner_margin(Margin::symmetric(24.0, 18.0));

    CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
        // Header toolbar matching ArtCraft Launcher top bar
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("LOCAL RECORDINGS & PROJECTS")
                        .strong()
                        .monospace()
                        .size(16.0)
                        .color(palette.text_primary),
                );
                ui.label(
                    RichText::new(format!(
                        "DIRECTORY: {}",
                        app.settings.recording.default_recordings_dir.display()
                    ))
                    .monospace()
                    .size(10.5)
                    .color(palette.text_muted),
                );
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui.add(primary_cta_button("Open File...", palette)).clicked() {
                    app.open_project_dialog();
                }
                if ui
                    .add(secondary_box_button("Refresh Folder", palette))
                    .clicked()
                {
                    app.library = RecordingLibrary::scan_directory(
                        &app.settings.recording.default_recordings_dir,
                    );
                }
                ui.add(
                    egui::TextEdit::singleline(&mut app.library_search)
                        .desired_width(210.0)
                        .hint_text("Search recordings..."),
                );
            });
        });

        ui.add_space(14.0);
        ui.separator();
        ui.add_space(14.0);

        let query = app.library_search.to_ascii_lowercase();
        let filtered: Vec<_> = app
            .library
            .entries
            .iter()
            .filter(|e| query.is_empty() || e.title.to_ascii_lowercase().contains(&query))
            .cloned()
            .collect();

        if filtered.is_empty() {
            boxed_frame(palette).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.add_space(48.0);
                    ui.label(
                        RichText::new("NO LOCAL RECORDINGS FOUND")
                            .monospace()
                            .strong()
                            .size(14.0)
                            .color(palette.text_primary),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "Capture a screen recording or open an existing MP4 / .recordly project to begin editing.",
                        )
                        .size(12.5)
                        .color(palette.text_muted),
                    );
                    ui.add_space(16.0);
                    if ui
                        .add(primary_cta_button("Open Video or Project...", palette))
                        .clicked()
                    {
                        app.open_project_dialog();
                    }
                    ui.add_space(48.0);
                });
            });
        } else {
            let avail_w = ui.available_width();
            let cols = if avail_w >= 960.0 {
                3
            } else if avail_w >= 620.0 {
                2
            } else {
                1
            };
            let card_w = ((avail_w - ((cols as f32 - 1.0) * 12.0)) / (cols as f32)).max(240.0);

            ScrollArea::vertical().show(ui, |ui| {
                for row_chunk in filtered.chunks(cols) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        for (col_idx, entry) in row_chunk.iter().enumerate() {
                            let is_proj = entry.project_path.is_some();
                            let card_frame = egui::Frame::none()
                                .fill(palette.panel_bg)
                                .stroke(Stroke::new(1.0_f32, palette.hairline))
                                .rounding(Rounding::same(0.0))
                                .inner_margin(Margin::same(14.0));

                            card_frame.show(ui, |ui| {
                                ui.set_width(card_w - 28.0);
                                ui.vertical(|ui| {
                                    // Top metadata strip
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("{:02}", col_idx + 1))
                                                .monospace()
                                                .strong()
                                                .size(10.5)
                                                .color(palette.index_red),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{:.2} MB",
                                                entry.file_size_bytes as f64 / (1024.0 * 1024.0)
                                            ))
                                            .monospace()
                                            .size(10.5)
                                            .color(palette.text_muted),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if is_proj {
                                                    status_badge(
                                                        ui,
                                                        "PROJECT",
                                                        palette.accent_amber_bg,
                                                        palette.accent_amber_fg,
                                                    );
                                                } else {
                                                    status_badge(
                                                        ui,
                                                        "MP4 VIDEO",
                                                        palette.accent_blue_bg,
                                                        palette.accent_blue_fg,
                                                    );
                                                }
                                            },
                                        );
                                    });

                                    ui.add_space(10.0);
                                    ui.label(
                                        RichText::new(&entry.title)
                                            .strong()
                                            .size(14.0)
                                            .color(palette.text_primary),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(entry.video_path.display().to_string())
                                            .monospace()
                                            .size(10.0)
                                            .color(palette.text_muted),
                                    );

                                    ui.add_space(14.0);
                                    let open_btn = primary_cta_button("Open in Studio", palette)
                                        .min_size(Vec2::new(ui.available_width(), 30.0));
                                    if ui.add(open_btn).clicked() {
                                        path_to_open = Some(
                                            entry
                                                .project_path
                                                .clone()
                                                .unwrap_or_else(|| entry.video_path.clone()),
                                        );
                                    }
                                });
                            });
                        }
                    });
                    ui.add_space(12.0);
                }
            });
        }
    });

    if let Some(p) = path_to_open {
        app.load_path(p);
    }
}
