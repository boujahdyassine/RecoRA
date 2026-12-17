//! Native Windows 10 Recording HUD & Display/Window Source Selector in boxed ArtCraft layout.

use crate::state::RecoRaApp;
use crate::theme::{
    boxed_frame, boxed_tab_button, primary_cta_button, secondary_box_button, section_heading,
    status_badge,
};
use egui::{CentralPanel, Color32, Margin, RichText, Rounding, Stroke, Vec2};
use recora_capture::CaptureSourceKind;
use std::sync::atomic::Ordering;

pub fn show_recorder_workspace(app: &mut RecoRaApp, ctx: &egui::Context) {
    let palette = app.palette;
    let is_recording = app.capture.metrics.is_recording.load(Ordering::Relaxed);
    let is_paused = app.capture.metrics.is_paused.load(Ordering::Relaxed);
    let level = (app.capture.metrics.audio_level_milli.load(Ordering::Relaxed) as f32) / 1000.0;

    let panel_frame = egui::Frame::none()
        .fill(palette.canvas_bg)
        .inner_margin(Margin::symmetric(24.0, 20.0));

    CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.set_max_width(780.0);

            // Workspace header strip
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("SCREEN & AUDIO RECORDER")
                            .strong()
                            .monospace()
                            .size(18.0)
                            .color(palette.text_primary),
                    );
                    ui.label(
                        RichText::new(
                            "Windows Graphics Capture  /  WASAPI Loopback & Mic  /  Media Foundation H.264",
                        )
                        .monospace()
                        .size(11.0)
                        .color(palette.text_muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if is_recording {
                        status_badge(
                            ui,
                            "CAPTURE ACTIVE",
                            Color32::from_rgb(48, 12, 14),
                            palette.index_red,
                        );
                    } else {
                        status_badge(
                            ui,
                            "WIN10 WGC READY",
                            palette.accent_blue_bg,
                            palette.accent_blue_fg,
                        );
                    }
                });
            });

            ui.add_space(16.0);

            // 01 / Capture Source Box
            boxed_frame(palette).show(ui, |ui| {
                ui.horizontal(|ui| {
                    section_heading(ui, "01", "Capture Source", palette);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(secondary_box_button("Refresh Sources", palette))
                            .clicked()
                        {
                            app.available_sources = recora_capture::enumerate_capture_sources();
                            app.selected_source_idx = 0;
                        }
                    });
                });

                egui::ScrollArea::vertical()
                    .max_height(210.0)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        for (idx, src) in app.available_sources.iter().enumerate() {
                            let kind_tag = match src.kind {
                                CaptureSourceKind::Display { .. } => "DISPLAY",
                                CaptureSourceKind::Window { .. } => "WINDOW ",
                                CaptureSourceKind::Area { .. } => "AREA   ",
                            };
                            let active = app.selected_source_idx == idx;
                            let label = format!(
                                "[{kind_tag}]  {}  ({}x{})",
                                src.name, src.bounds.width, src.bounds.height
                            );
                            let btn = egui::Button::new(
                                RichText::new(label)
                                    .monospace()
                                    .size(11.5)
                                    .color(if active {
                                        palette.cta_fg
                                    } else {
                                        palette.text_primary
                                    }),
                            )
                            .fill(if active {
                                palette.cta_bg
                            } else {
                                palette.surface_alt
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active {
                                    palette.cta_bg
                                } else {
                                    palette.hairline
                                },
                            ))
                            .rounding(Rounding::same(0.0))
                            .min_size(Vec2::new(ui.available_width(), 28.0));

                            if ui.add(btn).clicked() {
                                app.selected_source_idx = idx;
                            }
                        }
                    });
            });

            ui.add_space(12.0);

            // 02 / Audio & Capture Options
            boxed_frame(palette).show(ui, |ui| {
                section_heading(ui, "02", "Audio, Cursor & Frame Rate", palette);

                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(
                        &mut app.settings.recording.capture_system_audio,
                        "System Audio (WASAPI)",
                    );
                    ui.checkbox(
                        &mut app.settings.recording.capture_microphone,
                        "Microphone",
                    );
                    ui.checkbox(
                        &mut app.settings.recording.record_cursor_telemetry,
                        "Cursor Telemetry (120Hz)",
                    );
                    ui.checkbox(
                        &mut app.settings.recording.prefer_hardware_encoder,
                        "Hardware H.264",
                    );
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(
                        RichText::new("FPS")
                            .monospace()
                            .size(11.0)
                            .color(palette.text_muted),
                    );
                    for fps in [30u32, 60, 120] {
                        if ui
                            .add(boxed_tab_button(
                                &format!("{fps}"),
                                app.settings.recording.fps == fps,
                                palette,
                            ))
                            .clicked()
                        {
                            app.settings.recording.fps = fps;
                        }
                    }

                    ui.add_space(16.0);
                    ui.label(
                        RichText::new("COUNTDOWN")
                            .monospace()
                            .size(11.0)
                            .color(palette.text_muted),
                    );
                    for sec in [0u32, 3, 5] {
                        if ui
                            .add(boxed_tab_button(
                                &format!("{sec}S"),
                                app.settings.recording.countdown_seconds == sec,
                                palette,
                            ))
                            .clicked()
                        {
                            app.settings.recording.countdown_seconds = sec;
                        }
                    }
                });

                // Sharp rectangular audio level meter
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("AUDIO RMS")
                            .monospace()
                            .size(10.5)
                            .color(palette.text_muted),
                    );
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(260.0, 10.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(rect, Rounding::same(0.0), palette.canvas_bg);
                    let mut fill_rect = rect;
                    fill_rect.max.x = rect.min.x + rect.width() * level.clamp(0.0, 1.0);
                    ui.painter().rect_filled(
                        fill_rect,
                        Rounding::same(0.0),
                        palette.accent_green_fg,
                    );
                    ui.painter().rect_stroke(
                        rect,
                        Rounding::same(0.0),
                        Stroke::new(1.0_f32, palette.hairline),
                    );
                });
            });

            ui.add_space(14.0);

            // 03 / Action Controls Box
            boxed_frame(palette).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if let Some(deadline) = app.countdown_deadline {
                        let rem = deadline
                            .saturating_duration_since(std::time::Instant::now())
                            .as_secs_f32()
                            .ceil()
                            .max(1.0) as u32;
                        status_badge(
                            ui,
                            &format!("STARTING IN {rem}..."),
                            Color32::from_rgb(48, 12, 14),
                            palette.index_red,
                        );
                        if ui
                            .add(
                                secondary_box_button("Cancel Countdown", palette)
                                    .min_size(Vec2::new(150.0, 36.0)),
                            )
                            .clicked()
                        {
                            app.cancel_countdown();
                        }
                    } else if !is_recording {
                        let start_btn = primary_cta_button("Start Recording", palette)
                            .min_size(Vec2::new(190.0, 36.0));
                        if ui.add(start_btn).clicked() {
                            let _ = app.settings.save();
                            app.request_start_recording();
                        }
                        ui.label(
                            RichText::new(format!(
                                "OUTPUT DIR: {}",
                                app.settings.recording.default_recordings_dir.display()
                            ))
                            .monospace()
                            .size(10.5)
                            .color(palette.text_muted),
                        );
                    } else {
                        let pause_label = if is_paused { "Resume" } else { "Pause" };
                        if ui
                            .add(
                                secondary_box_button(pause_label, palette)
                                    .min_size(Vec2::new(110.0, 36.0)),
                            )
                            .clicked()
                        {
                            app.capture.set_paused(!is_paused);
                        }

                        let stop_btn = egui::Button::new(
                            RichText::new("STOP & OPEN IN STUDIO")
                                .strong()
                                .monospace()
                                .size(11.5)
                                .color(Color32::WHITE),
                        )
                        .fill(palette.danger)
                        .stroke(Stroke::new(1.0_f32, palette.danger))
                        .rounding(Rounding::same(0.0))
                        .min_size(Vec2::new(200.0, 36.0));
                        if ui.add(stop_btn).clicked() {
                            app.stop_recording_and_open_editor();
                        }

                        let frames = app.capture.metrics.encoded_frames.load(Ordering::Relaxed);
                        let secs = app.capture.elapsed_recording_ms() / 1000.0;
                        ui.label(
                            RichText::new(format!(
                                "{:02}:{:02}  /  {} FRAMES ENCODED",
                                (secs as u64) / 60,
                                (secs as u64) % 60,
                                frames
                            ))
                            .monospace()
                            .size(11.5)
                            .color(palette.text_primary),
                        );
                    }
                });
            });
        });
    });
}
