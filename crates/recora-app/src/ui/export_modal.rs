//! Boxed Export Settings & Progress Modal with Native Windows Media Foundation MP4,
//! standalone GIF rendering, aspect-ratio-aware resolution sizing, cached FFmpeg detection,
//! one-click Reveal in Explorer, and guaranteed terminal states.

use crate::state::RecoRaApp;
use crate::theme::{
    boxed_frame, boxed_tab_button, primary_cta_button, secondary_box_button, section_heading,
    status_badge,
};
use egui::{Color32, Margin, RichText, Rounding, Stroke, Vec2, Window};
use recora_export::{
    estimate_export_size_bytes, resolve_export_dimensions, ExportFormat, ExportJobConfig,
    ExportQuality,
};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

pub fn show_export_modal(app: &mut RecoRaApp, ctx: &egui::Context) {
    let palette = app.palette;
    let mut open = app.show_export_modal;
    let total_ms = app.projection().total_output_duration_ms.max(1000.0);
    let is_running = app.is_export_running();
    let ffmpeg_found = app.ffmpeg_detected;
    let (src_w, src_h) = app.video_dimensions;
    let (resolved_w, resolved_h) =
        resolve_export_dimensions(app.export_height, app.project.editor.aspect_ratio, src_w, src_h);

    Window::new(
        RichText::new("EXPORT VIDEO")
            .monospace()
            .strong()
            .size(13.0)
            .color(palette.text_primary),
    )
    .open(&mut open)
    .collapsible(false)
    .resizable(false)
    .default_width(500.0)
    .show(ctx, |ui| {
        ui.spacing_mut().item_spacing.y = 10.0;

        // 01 / Format & Quality
        boxed_frame(palette).show(ui, |ui| {
            section_heading(ui, "01", "Output Format & Quality", palette);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui
                    .add(boxed_tab_button(
                        "MP4 (H.264)",
                        app.export_format == ExportFormat::Mp4,
                        palette,
                    ))
                    .clicked()
                {
                    app.export_format = ExportFormat::Mp4;
                }
                if ui
                    .add(boxed_tab_button(
                        "GIF (Animated)",
                        app.export_format == ExportFormat::Gif,
                        palette,
                    ))
                    .clicked()
                {
                    app.export_format = ExportFormat::Gif;
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (q, lbl) in [
                    (ExportQuality::Draft, "Draft"),
                    (ExportQuality::Standard, "Standard"),
                    (ExportQuality::High, "High"),
                    (ExportQuality::Studio, "Studio"),
                ] {
                    if ui
                        .add(boxed_tab_button(lbl, app.export_quality == q, palette))
                        .clicked()
                    {
                        app.export_quality = q;
                    }
                }
            });
        });

        // 02 / Resolution & Frame Rate
        boxed_frame(palette).show(ui, |ui| {
            section_heading(ui, "02", "Resolution & Frame Rate", palette);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (short_edge, lbl) in [
                    (720u32, "720p"),
                    (1080u32, "1080p"),
                    (1440u32, "1440p"),
                    (2160u32, "4K"),
                ] {
                    let active = app.export_height == short_edge;
                    if ui.add(boxed_tab_button(lbl, active, palette)).clicked() {
                        app.export_height = short_edge;
                        let (w, _) = resolve_export_dimensions(
                            short_edge,
                            app.project.editor.aspect_ratio,
                            src_w,
                            src_h,
                        );
                        app.export_width = w;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    status_badge(
                        ui,
                        &format!("{resolved_w}x{resolved_h}"),
                        palette.surface_alt,
                        palette.text_primary,
                    );
                });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for fps in [15u32, 30, 60] {
                    if ui
                        .add(boxed_tab_button(
                            &format!("{fps} FPS"),
                            app.export_fps == fps,
                            palette,
                        ))
                        .clicked()
                    {
                        app.export_fps = fps;
                    }
                }
            });
        });

        // 03 / Engine & Sidecars
        boxed_frame(palette).show(ui, |ui| {
            section_heading(ui, "03", "Render Engine & Sidecars", palette);
            ui.horizontal(|ui| {
                status_badge(
                    ui,
                    "NATIVE MF H.264 READY",
                    palette.accent_green_bg,
                    palette.accent_green_fg,
                );
                if ffmpeg_found {
                    status_badge(
                        ui,
                        "FFMPEG AUDIO MUX READY",
                        palette.accent_blue_bg,
                        palette.accent_blue_fg,
                    );
                } else {
                    status_badge(
                        ui,
                        "FFMPEG OPTIONAL",
                        palette.accent_amber_bg,
                        palette.accent_amber_fg,
                    );
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.checkbox(&mut app.export_srt, "SRT Captions");
                ui.checkbox(&mut app.export_vtt, "WebVTT Captions");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(secondary_box_button("Locate ffmpeg.exe", palette))
                        .clicked()
                    {
                        app.browse_custom_ffmpeg();
                    }
                });
            });

            let preview_cfg = ExportJobConfig {
                source_video: PathBuf::from(&app.project.video_path),
                extra_audio_tracks: vec![],
                output_path: PathBuf::from("out"),
                format: app.export_format,
                quality: app.export_quality,
                width: resolved_w,
                height: resolved_h,
                fps: app.export_fps,
                export_srt_sidecar: app.export_srt,
                export_vtt_sidecar: app.export_vtt,
                custom_ffmpeg_path: None,
            };
            let est_mb =
                estimate_export_size_bytes(&preview_cfg, total_ms) as f64 / (1024.0 * 1024.0);
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "ESTIMATED OUTPUT: ~{est_mb:.1} MB  |  DURATION: {:.1}s",
                    total_ms / 1000.0
                ))
                .monospace()
                .size(11.0)
                .color(palette.text_muted),
            );
        });

        // Live Progress & Terminal Status Banner
        let mut last_out: Option<PathBuf> = None;
        if let Some(ref prog) = app.export_progress {
            let finished = prog.finished.load(Ordering::Relaxed);
            let failed = prog.failed.load(Ordering::Relaxed);
            let frac = prog.fraction().clamp(0.0, 1.0);

            if finished && !failed {
                if let Ok(guard) = app.last_export_output_path.lock() {
                    last_out = guard.clone();
                }
            }

            let (bar_col, border_col) = if failed {
                (palette.index_red, palette.index_red)
            } else if finished {
                (palette.accent_green_fg, palette.accent_green_fg)
            } else {
                (palette.cta_bg, palette.hairline)
            };

            // Sharp 0px rectangular progress track
            let (bar_rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), egui::Sense::hover());
            let p = ui.painter();
            p.rect_filled(bar_rect, Rounding::same(0.0), palette.canvas_bg);
            let mut fill = bar_rect;
            fill.max.x = bar_rect.min.x + bar_rect.width() * frac;
            p.rect_filled(fill, Rounding::same(0.0), bar_col);
            p.rect_stroke(bar_rect, Rounding::same(0.0), Stroke::new(1.0_f32, border_col));
            p.text(
                bar_rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("{}%", (frac * 100.0).round() as u32),
                egui::FontId::monospace(10.5),
                if frac > 0.52 && !failed {
                    palette.cta_fg
                } else {
                    palette.text_primary
                },
            );

            if let Ok(guard) = app.export_status_message.lock() {
                if let Some(ref msg) = *guard {
                    let (msg_bg, msg_fg) = if failed {
                        (Color32::from_rgb(42, 12, 14), palette.index_red)
                    } else if finished {
                        (palette.accent_green_bg, palette.accent_green_fg)
                    } else {
                        (palette.surface_alt, palette.text_muted)
                    };
                    egui::Frame::none()
                        .fill(msg_bg)
                        .stroke(Stroke::new(1.0_f32, msg_fg.linear_multiply(0.5)))
                        .rounding(Rounding::same(0.0))
                        .inner_margin(Margin::symmetric(10.0, 6.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(msg)
                                    .monospace()
                                    .size(11.0)
                                    .color(msg_fg),
                            );
                        });
                }
            }
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let cta_label = if is_running {
                "Exporting..."
            } else {
                "Start Export..."
            };
            if ui
                .add_enabled(!is_running, primary_cta_button(cta_label, palette))
                .clicked()
            {
                app.launch_export();
            }

            if is_running {
                if let Some(ref prog) = app.export_progress {
                    if ui
                        .add(secondary_box_button("Cancel Export", palette))
                        .clicked()
                    {
                        prog.cancelled.store(true, Ordering::SeqCst);
                    }
                }
            } else if let Some(ref out_file) = last_out {
                if ui
                    .add(secondary_box_button("Reveal in Explorer", palette))
                    .clicked()
                {
                    reveal_in_explorer(out_file);
                }
            }
        });
    });

    app.show_export_modal = open;
}

fn reveal_in_explorer(path: &PathBuf) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
    }
}
