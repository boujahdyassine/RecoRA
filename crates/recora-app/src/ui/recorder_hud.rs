//! Native Windows 10 Recording HUD & Display/Window Source Selector.

use crate::state::RecoRaApp;
use egui::{CentralPanel, Color32, RichText, Rounding, Stroke, Vec2};
use recora_capture::CaptureSourceKind;
use std::sync::atomic::Ordering;

pub fn show_recorder_workspace(app: &mut RecoRaApp, ctx: &egui::Context) {
    let palette = app.palette;
    let is_recording = app.capture.metrics.is_recording.load(Ordering::Relaxed);
    let is_paused = app.capture.metrics.is_paused.load(Ordering::Relaxed);
    let level = (app.capture.metrics.audio_level_milli.load(Ordering::Relaxed) as f32) / 1000.0;

    CentralPanel::default().show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(28.0);
            ui.heading(RichText::new("Screen & Audio Recorder").size(22.0));
            ui.label(
                RichText::new("Windows Graphics Capture · WASAPI Loopback & Mic · Media Foundation H.264")
                    .color(palette.text_muted),
            );
            ui.add_space(20.0);

            egui::Frame::none()
                .fill(palette.panel_bg)
                .stroke(Stroke::new(1.0_f32, palette.hairline))
                .rounding(Rounding::same(12.0))
                .inner_margin(20.0)
                .show(ui, |ui| {
                    ui.set_max_width(680.0);

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Capture Source").strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Refresh Windows").clicked() {
                                app.available_sources = recora_capture::enumerate_capture_sources();
                                app.selected_source_idx = 0;
                            }
                        });
                    });
                    ui.add_space(6.0);

                    egui::ScrollArea::vertical()
                        .max_height(190.0)
                        .show(ui, |ui| {
                            for (idx, src) in app.available_sources.iter().enumerate() {
                                let kind_tag = match src.kind {
                                    CaptureSourceKind::Display { .. } => "Display",
                                    CaptureSourceKind::Window { .. } => "Window",
                                    CaptureSourceKind::Area { .. } => "Area",
                                };
                                let label = format!(
                                    "[{}] {} ({}×{})",
                                    kind_tag, src.name, src.bounds.width, src.bounds.height
                                );
                                ui.selectable_value(&mut app.selected_source_idx, idx, label);
                            }
                        });

                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(10.0);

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
                        ui.label("Frame Rate:");
                        for fps in [30u32, 60, 120] {
                            ui.selectable_value(
                                &mut app.settings.recording.fps,
                                fps,
                                format!("{fps} fps"),
                            );
                        }
                        ui.add_space(16.0);
                        ui.label("Countdown:");
                        for sec in [0u32, 3, 5] {
                            ui.selectable_value(
                                &mut app.settings.recording.countdown_seconds,
                                sec,
                                format!("{sec}s"),
                            );
                        }
                    });

                    // Live RMS Audio Level Bar
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Audio Meter").small().color(palette.text_muted));
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(220.0, 8.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(rect, Rounding::same(4.0), palette.surface_alt);
                        let mut fill_rect = rect;
                        fill_rect.max.x = rect.min.x + rect.width() * level.clamp(0.0, 1.0);
                        ui.painter()
                            .rect_filled(fill_rect, Rounding::same(4.0), palette.audio_track);
                    });

                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        if !is_recording {
                            let start_btn = egui::Button::new(
                                RichText::new("Start Recording").strong().size(15.0).color(Color32::WHITE),
                            )
                            .fill(palette.danger)
                            .min_size(Vec2::new(170.0, 38.0));
                            if ui.add(start_btn).clicked() {
                                let _ = app.settings.save();
                                app.start_recording();
                            }
                        } else {
                            let pause_label = if is_paused { "Resume" } else { "Pause" };
                            if ui
                                .add(egui::Button::new(pause_label).min_size(Vec2::new(100.0, 38.0)))
                                .clicked()
                            {
                                app.capture.set_paused(!is_paused);
                            }

                            let stop_btn = egui::Button::new(
                                RichText::new("Stop & Edit").strong().color(Color32::WHITE),
                            )
                            .fill(palette.accent)
                            .min_size(Vec2::new(140.0, 38.0));
                            if ui.add(stop_btn).clicked() {
                                app.stop_recording_and_open_editor();
                            }

                            let frames = app.capture.metrics.encoded_frames.load(Ordering::Relaxed);
                            let secs = app.capture.elapsed_recording_ms() / 1000.0;
                            ui.label(
                                RichText::new(format!(
                                    "{:02}:{:02} · {} frames encoded",
                                    (secs as u64) / 60,
                                    (secs as u64) % 60,
                                    frames
                                ))
                                .monospace(),
                            );
                        }
                    });
                });
        });
    });
}
