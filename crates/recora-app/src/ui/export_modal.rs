//! Export Settings & Progress Modal (MP4 H.264/AAC & Two-Pass Optimized GIF).

use crate::state::RecoRaApp;
use egui::{Color32, RichText, Window};
use recora_export::{estimate_export_size_bytes, ExportFormat, ExportJobConfig, ExportQuality};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

pub fn show_export_modal(app: &mut RecoRaApp, ctx: &egui::Context) {
    let mut open = app.show_export_modal;
    let total_ms = app.projection().total_output_duration_ms.max(1000.0);

    Window::new("Export Video")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .show(ctx, |ui| {
            ui.label(RichText::new("Output Format").strong());
            ui.horizontal(|ui| {
                ui.selectable_value(&mut app.export_format, ExportFormat::Mp4, "MP4 (H.264 / AAC)");
                ui.selectable_value(
                    &mut app.export_format,
                    ExportFormat::Gif,
                    "GIF (Two-Pass Palette)",
                );
            });

            ui.add_space(10.0);
            ui.label(RichText::new("Quality Preset").strong());
            ui.horizontal(|ui| {
                for (q, lbl) in [
                    (ExportQuality::Draft, "Draft"),
                    (ExportQuality::Standard, "Standard"),
                    (ExportQuality::High, "High"),
                    (ExportQuality::Studio, "Studio"),
                ] {
                    ui.selectable_value(&mut app.export_quality, q, lbl);
                }
            });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label("Resolution:");
                for (w, h, lbl) in [
                    (1280u32, 720u32, "720p"),
                    (1920, 1080, "1080p"),
                    (2560, 1440, "1440p"),
                    (3840, 2160, "4K"),
                ] {
                    if ui
                        .selectable_label(app.export_width == w && app.export_height == h, lbl)
                        .clicked()
                    {
                        app.export_width = w;
                        app.export_height = h;
                    }
                }
            });

            ui.horizontal(|ui| {
                ui.label("Frame Rate:");
                for fps in [15u32, 30, 60] {
                    ui.selectable_value(&mut app.export_fps, fps, format!("{fps} fps"));
                }
            });

            ui.add_space(8.0);
            ui.checkbox(&mut app.export_srt, "Export SRT caption sidecar");
            ui.checkbox(&mut app.export_vtt, "Export WebVTT caption sidecar");

            let preview_cfg = ExportJobConfig {
                source_video: PathBuf::from(&app.project.video_path),
                extra_audio_tracks: vec![],
                output_path: PathBuf::from("out"),
                format: app.export_format,
                quality: app.export_quality,
                width: app.export_width,
                height: app.export_height,
                fps: app.export_fps,
                export_srt_sidecar: app.export_srt,
                export_vtt_sidecar: app.export_vtt,
                custom_ffmpeg_path: None,
            };
            let est_mb = estimate_export_size_bytes(&preview_cfg, total_ms) as f64 / (1024.0 * 1024.0);
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("Estimated output size: ~{est_mb:.1} MB"))
                    .monospace()
                    .color(app.palette.text_muted),
            );

            if let Some(ref prog) = app.export_progress {
                ui.add_space(10.0);
                ui.add(egui::ProgressBar::new(prog.fraction()).show_percentage());
                if !prog.finished.load(Ordering::Relaxed) && ui.button("Cancel Export").clicked() {
                    prog.cancelled.store(true, Ordering::SeqCst);
                }
            }

            if let Ok(guard) = app.export_status_message.lock() {
                if let Some(ref msg) = *guard {
                    ui.add_space(6.0);
                    ui.label(RichText::new(msg).small());
                }
            }

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let btn = egui::Button::new(
                    RichText::new("Start Export...").strong().color(Color32::WHITE),
                )
                .fill(app.palette.accent);
                if ui.add(btn).clicked() {
                    app.launch_export();
                }
            });
        });

    app.show_export_modal = open;
}
