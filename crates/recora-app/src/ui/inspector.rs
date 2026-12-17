//! Right-hand tabbed Studio Inspector covering every Recordly editing category.

use crate::state::{InspectorTab, RecoRaApp};
use egui::{RichText, ScrollArea, SidePanel};
use recora_core::{
    AnnotationPosition, AnnotationRegion, AnnotationSize, AnnotationTextStyle, AnnotationType,
    AspectRatio, AudioRegion, CaptionCue, CursorClickEffectStyle, CursorStyle, WebcamShape,
    ZoomDepth, ZoomFocus, ZoomRegion, ZoomTransitionEasing, BUILT_IN_WALLPAPERS,
};
use recora_export::{export_srt, parse_srt, ModelDownloadProgress, WHISPER_MODELS};
use recora_timeline::auto_generate_zoom_regions;
use std::sync::Arc;

pub fn show_inspector(app: &mut RecoRaApp, ctx: &egui::Context) {
    let palette = app.palette;
    SidePanel::right("recora_inspector")
        .resizable(true)
        .default_width(310.0)
        .min_width(270.0)
        .max_width(420.0)
        .show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let tabs = [
                    (InspectorTab::Scene, "Scene"),
                    (InspectorTab::Cursor, "Cursor"),
                    (InspectorTab::Zoom, "Zoom"),
                    (InspectorTab::Webcam, "Webcam"),
                    (InspectorTab::Annotations, "Annotate"),
                    (InspectorTab::Captions, "Captions"),
                    (InspectorTab::Audio, "Audio"),
                    (InspectorTab::Crop, "Crop"),
                ];
                for (tab, label) in tabs {
                    ui.selectable_value(&mut app.inspector_tab, tab, label);
                }
            });
            ui.separator();

            ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(6.0);
                match app.inspector_tab {
                    InspectorTab::Scene => show_scene_tab(app, ui),
                    InspectorTab::Cursor => show_cursor_tab(app, ui),
                    InspectorTab::Zoom => show_zoom_tab(app, ui),
                    InspectorTab::Webcam => show_webcam_tab(app, ui),
                    InspectorTab::Annotations => show_annotations_tab(app, ui),
                    InspectorTab::Captions => show_captions_tab(app, ui),
                    InspectorTab::Audio => show_audio_tab(app, ui),
                    InspectorTab::Crop => show_crop_tab(app, ui),
                }
                ui.add_space(12.0);
                let _ = palette;
            });
        });
}

fn show_scene_tab(app: &mut RecoRaApp, ui: &mut egui::Ui) {
    ui.label(RichText::new("Aspect Ratio").strong());
    ui.horizontal_wrapped(|ui| {
        for (ratio, label) in [
            (AspectRatio::Ratio16x9, "16:9"),
            (AspectRatio::Ratio9x16, "9:16"),
            (AspectRatio::Ratio1x1, "1:1"),
            (AspectRatio::Ratio4x3, "4:3"),
            (AspectRatio::Ratio4x5, "4:5"),
            (AspectRatio::Auto, "Auto"),
        ] {
            if ui
                .selectable_label(app.project.editor.aspect_ratio == ratio, label)
                .clicked()
            {
                app.push_undo_snapshot();
                app.project.editor.aspect_ratio = ratio;
            }
        }
    });

    ui.add_space(10.0);
    ui.label(RichText::new("Wallpaper & Background").strong());
    for wp in BUILT_IN_WALLPAPERS {
        let selected = app.project.editor.wallpaper == wp.id;
        if ui.selectable_label(selected, wp.label).clicked() {
            app.push_undo_snapshot();
            app.project.editor.wallpaper = wp.id.to_string();
        }
    }
    if ui.button("Use Current Windows Wallpaper").clicked() {
        if let Some(p) = recora_capture::get_windows_desktop_wallpaper() {
            app.push_undo_snapshot();
            app.project.editor.wallpaper = p.to_string_lossy().to_string();
            app.set_status("Applied current Windows desktop wallpaper");
        } else {
            app.set_status("Could not locate Windows desktop wallpaper");
        }
    }

    ui.add_space(10.0);
    ui.label(RichText::new("Frame & Shadow").strong());
    let mut pad = app.project.editor.padding.left;
    if ui
        .add(egui::Slider::new(&mut pad, 0.0..=35.0).text("Padding %"))
        .changed()
    {
        app.project.editor.padding.left = pad;
        app.project.editor.padding.right = pad;
        app.project.editor.padding.top = pad;
        app.project.editor.padding.bottom = pad;
    }
    ui.add(
        egui::Slider::new(&mut app.project.editor.border_radius, 0.0..=48.0).text("Squircle Radius"),
    );
    ui.add(
        egui::Slider::new(&mut app.project.editor.shadow_intensity, 0.0..=1.0).text("Drop Shadow"),
    );
    ui.add(
        egui::Slider::new(&mut app.project.editor.background_blur, 0.0..=1.0).text("Backdrop Blur"),
    );
}

fn show_cursor_tab(app: &mut RecoRaApp, ui: &mut egui::Ui) {
    let ed = &mut app.project.editor;
    ui.checkbox(&mut ed.show_cursor, "Show Smoothed Cursor");
    ui.checkbox(&mut ed.always_use_pointer_cursor, "Always Use Arrow Pointer");
    ui.checkbox(&mut ed.loop_cursor, "Loop Cursor Seam");
    ui.checkbox(&mut ed.cursor_idle_hide.enabled, "Auto-Hide When Idle");

    ui.add_space(8.0);
    egui::ComboBox::from_id_salt("cursor_style_combo")
        .selected_text(format!("{:?}", ed.cursor_style))
        .show_ui(ui, |ui| {
            for style in [
                CursorStyle::Tahoe,
                CursorStyle::Windows,
                CursorStyle::Macos,
                CursorStyle::Circle,
                CursorStyle::Classic,
            ] {
                ui.selectable_value(&mut ed.cursor_style, style.clone(), format!("{style:?}"));
            }
        });

    ui.add_space(6.0);
    ui.add(egui::Slider::new(&mut ed.cursor_size, 1.0..=6.0).text("Cursor Size"));
    ui.add(egui::Slider::new(&mut ed.cursor_smoothing, 0.0..=1.0).text("Spring Smoothing"));
    ui.add(egui::Slider::new(&mut ed.cursor_sway, 0.0..=1.5).text("Velocity Sway"));
    ui.add(egui::Slider::new(&mut ed.cursor_motion_blur, 0.0..=1.0).text("Motion Blur"));
    ui.add(egui::Slider::new(&mut ed.cursor_click_bounce, 0.0..=5.0).text("Click Bounce"));

    ui.add_space(8.0);
    ui.label(RichText::new("Click Ripple Effect").strong());
    egui::ComboBox::from_id_salt("click_effect_combo")
        .selected_text(format!("{:?}", ed.cursor_click_effect))
        .show_ui(ui, |ui| {
            for eff in [
                CursorClickEffectStyle::None,
                CursorClickEffectStyle::Ring,
                CursorClickEffectStyle::Pulse,
                CursorClickEffectStyle::Ripple,
                CursorClickEffectStyle::Spotlight,
            ] {
                ui.selectable_value(&mut ed.cursor_click_effect, eff, format!("{eff:?}"));
            }
        });
    ui.add(egui::Slider::new(&mut ed.cursor_click_effect_scale, 0.5..=2.0).text("Ripple Scale"));
    ui.add(egui::Slider::new(&mut ed.cursor_click_effect_opacity, 0.0..=1.0).text("Ripple Opacity"));
}

fn show_zoom_tab(app: &mut RecoRaApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        if ui.button("+ Add Zoom Here").clicked() {
            app.push_undo_snapshot();
            let id = format!("zoom-{}", app.project.editor.zoom_regions.len() + 1);
            let start = app.playhead_ms;
            let end = (start + 2600.0).min(app.source_duration_ms);
            app.project.editor.zoom_regions.push(ZoomRegion {
                id: id.clone(),
                start_ms: start,
                end_ms: end,
                depth: ZoomDepth::D3,
                focus: ZoomFocus { cx: 0.5, cy: 0.5 },
                follow_cursor: false,
                easing: None,
            });
            app.selected_zoom_id = Some(id);
        }
        if ui.button("Auto-Zoom Clicks").clicked() {
            app.push_undo_snapshot();
            let auto = auto_generate_zoom_regions(
                &app.cursor_telemetry.clicks,
                app.source_duration_ms,
                ZoomDepth::D3,
            );
            let count = auto.len();
            app.project.editor.zoom_regions = auto;
            app.set_status(format!("Generated {count} automatic zoom regions"));
        }
    });

    ui.add_space(8.0);
    let ed = &mut app.project.editor;
    ui.checkbox(&mut ed.connect_zooms, "Smooth Connected Zooms");
    ui.add(egui::Slider::new(&mut ed.zoom_motion_blur, 0.0..=1.0).text("Zoom Motion Blur"));

    egui::ComboBox::from_id_salt("zoom_easing_combo")
        .selected_text(format!("{:?}", ed.zoom_in_easing))
        .show_ui(ui, |ui| {
            for e in [
                ZoomTransitionEasing::Recordly,
                ZoomTransitionEasing::Glide,
                ZoomTransitionEasing::Smooth,
                ZoomTransitionEasing::Snappy,
                ZoomTransitionEasing::Linear,
            ] {
                ui.selectable_value(&mut ed.zoom_in_easing, e, format!("{e:?}"));
            }
        });

    ui.add_space(8.0);
    ui.separator();
    if let Some(ref sel_id) = app.selected_zoom_id.clone() {
        if let Some(z) = app
            .project
            .editor
            .zoom_regions
            .iter_mut()
            .find(|r| &r.id == sel_id)
        {
            ui.label(RichText::new(format!("Selected: {}", z.id)).strong());
            ui.horizontal(|ui| {
                for (d, lbl) in [
                    (ZoomDepth::D1, "1.25x"),
                    (ZoomDepth::D2, "1.5x"),
                    (ZoomDepth::D3, "1.8x"),
                    (ZoomDepth::D4, "2.2x"),
                    (ZoomDepth::D5, "3.5x"),
                ] {
                    ui.selectable_value(&mut z.depth, d, lbl);
                }
            });
            ui.add(egui::Slider::new(&mut z.focus.cx, 0.0..=1.0).text("Focus X"));
            ui.add(egui::Slider::new(&mut z.focus.cy, 0.0..=1.0).text("Focus Y"));
            ui.checkbox(&mut z.follow_cursor, "Follow Cursor");
        }
    }
}

fn show_webcam_tab(app: &mut RecoRaApp, ui: &mut egui::Ui) {
    let cam = &mut app.project.editor.webcam;
    ui.checkbox(&mut cam.enabled, "Enable Webcam PiP Overlay");
    ui.checkbox(&mut cam.mirror, "Mirror Horizontally");
    ui.checkbox(&mut cam.react_to_zoom, "Scale Down During Zoom");

    ui.add_space(6.0);
    let mut shape = cam.shape.unwrap_or(WebcamShape::Circle);
    ui.horizontal(|ui| {
        ui.selectable_value(&mut shape, WebcamShape::Circle, "Circle");
        ui.selectable_value(&mut shape, WebcamShape::Squircle, "Squircle");
        ui.selectable_value(&mut shape, WebcamShape::Rectangle, "Rectangle");
    });
    cam.shape = Some(shape);

    ui.add(egui::Slider::new(&mut cam.size, 20.0..=90.0).text("Overlay Size"));
    ui.add(egui::Slider::new(&mut cam.roundness, 0.0..=48.0).text("Corner Roundness"));
    ui.add(egui::Slider::new(&mut cam.margin, 0.0..=64.0).text("Edge Margin"));
    ui.add(egui::Slider::new(&mut cam.shadow, 0.0..=1.0).text("Drop Shadow"));
}

fn show_annotations_tab(app: &mut RecoRaApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        if ui.button("+ Text Callout").clicked() {
            app.push_undo_snapshot();
            let id = format!("ann-{}", app.project.editor.annotation_regions.len() + 1);
            app.project.editor.annotation_regions.push(AnnotationRegion {
                id: id.clone(),
                start_ms: app.playhead_ms,
                end_ms: (app.playhead_ms + 3000.0).min(app.source_duration_ms),
                r#type: AnnotationType::Text,
                content: "Highlight".into(),
                text_content: Some("Key Step".into()),
                image_content: None,
                position: AnnotationPosition { x: 50.0, y: 24.0 },
                size: AnnotationSize { width: 28.0, height: 11.0 },
                style: AnnotationTextStyle::default(),
                z_index: 1,
                track_index: Some(0),
                figure_data: None,
                blur_intensity: None,
                blur_color: None,
                blur_mode: None,
            });
            app.selected_annotation_id = Some(id);
        }
        if ui.button("+ Blur Redaction").clicked() {
            app.push_undo_snapshot();
            let id = format!("blur-{}", app.project.editor.annotation_regions.len() + 1);
            app.project.editor.annotation_regions.push(AnnotationRegion {
                id: id.clone(),
                start_ms: app.playhead_ms,
                end_ms: (app.playhead_ms + 4000.0).min(app.source_duration_ms),
                r#type: AnnotationType::Blur,
                content: String::new(),
                text_content: None,
                image_content: None,
                position: AnnotationPosition { x: 50.0, y: 50.0 },
                size: AnnotationSize { width: 24.0, height: 14.0 },
                style: AnnotationTextStyle::default(),
                z_index: 2,
                track_index: Some(0),
                figure_data: None,
                blur_intensity: Some(20.0),
                blur_color: None,
                blur_mode: None,
            });
            app.selected_annotation_id = Some(id);
        }
    });

    ui.add_space(8.0);
    let mut remove_idx = None;
    for (idx, ann) in app.project.editor.annotation_regions.iter_mut().enumerate() {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{:?} ({})", ann.r#type, ann.id)).strong());
                if ui.small_button("Delete").clicked() {
                    remove_idx = Some(idx);
                }
            });
            if ann.r#type == AnnotationType::Text {
                let text = ann.text_content.get_or_insert_with(|| ann.content.clone());
                ui.text_edit_singleline(text);
            }
            ui.add(egui::Slider::new(&mut ann.position.x, 0.0..=100.0).text("Pos X %"));
            ui.add(egui::Slider::new(&mut ann.position.y, 0.0..=100.0).text("Pos Y %"));
        });
    }
    if let Some(i) = remove_idx {
        app.project.editor.annotation_regions.remove(i);
    }
}

fn show_captions_tab(app: &mut RecoRaApp, ui: &mut egui::Ui) {
    ui.checkbox(
        &mut app.project.editor.auto_caption_settings.enabled,
        "Show Styled Captions",
    );
    ui.add(
        egui::Slider::new(&mut app.project.editor.auto_caption_settings.font_size, 16.0..=64.0)
            .text("Font Size"),
    );
    ui.add(
        egui::Slider::new(&mut app.project.editor.auto_caption_settings.bottom_offset, 0.0..=30.0)
            .text("Bottom Offset %"),
    );

    ui.add_space(8.0);
    ui.label(RichText::new("On-Demand Whisper Models (Local)").strong());
    for model in WHISPER_MODELS {
        let model_path = app.settings.whisper_models_dir.join(model.filename);
        let exists = model_path.exists();
        ui.horizontal(|ui| {
            ui.label(format!(
                "{} ({:.0} MB)",
                model.label,
                model.approx_bytes as f64 / (1024.0 * 1024.0)
            ));
            if exists {
                ui.label(RichText::new("Ready").strong());
            } else if ui.small_button("Download").clicked() {
                let prog = Arc::new(ModelDownloadProgress::default());
                let prog_c = Arc::clone(&prog);
                let dir = app.settings.whisper_models_dir.clone();
                let id = model.id.to_string();
                let status_slot = Arc::clone(&app.model_download_status);
                app.model_download_progress = Some(prog);
                std::thread::spawn(move || {
                    let res = recora_export::download_whisper_model(&dir, &id, prog_c);
                    if let Ok(mut s) = status_slot.lock() {
                        *s = Some(match res {
                            Ok(p) => format!("Downloaded {}", p.display()),
                            Err(e) => format!("Download error: {e}"),
                        });
                    }
                });
            }
        });
    }

    if let Some(ref prog) = app.model_download_progress {
        ui.add(egui::ProgressBar::new(prog.fraction()).show_percentage());
    }
    if let Ok(guard) = app.model_download_status.lock() {
        if let Some(ref msg) = *guard {
            ui.label(RichText::new(msg).small());
        }
    }

    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui.button("+ Add Cue").clicked() {
            app.push_undo_snapshot();
            let idx = app.project.editor.auto_captions.len() + 1;
            app.project.editor.auto_captions.push(CaptionCue {
                id: format!("cue-{idx}"),
                start_ms: app.playhead_ms,
                end_ms: (app.playhead_ms + 2500.0).min(app.source_duration_ms),
                text: "New caption line".into(),
                words: None,
            });
            app.project.editor.auto_caption_settings.enabled = true;
        }
        if ui.button("Import SRT").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("SubRip Subtitle", &["srt"])
                .pick_file()
            {
                if let Ok(raw) = std::fs::read_to_string(&path) {
                    app.push_undo_snapshot();
                    app.project.editor.auto_captions = parse_srt(&raw);
                    app.project.editor.auto_caption_settings.enabled = true;
                    app.set_status("Imported SRT captions");
                }
            }
        }
        if ui.button("Export SRT").clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("SubRip Subtitle", &["srt"])
                .set_file_name("captions.srt")
                .save_file()
            {
                let _ = std::fs::write(&path, export_srt(&app.project.editor.auto_captions));
                app.set_status("Exported SRT sidecar");
            }
        }
    });

    ui.add_space(6.0);
    for cue in &mut app.project.editor.auto_captions {
        ui.text_edit_singleline(&mut cue.text);
    }
}

fn show_audio_tab(app: &mut RecoRaApp, ui: &mut egui::Ui) {
    if ui.button("+ Add Audio Overlay Track").clicked() {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Audio", &["wav", "mp3", "m4a", "ogg", "flac"])
            .pick_file()
        {
            app.push_undo_snapshot();
            let idx = app.project.editor.audio_regions.len() + 1;
            app.project.editor.audio_regions.push(AudioRegion {
                id: format!("audio-{idx}"),
                start_ms: app.playhead_ms,
                end_ms: (app.playhead_ms + 5000.0).min(app.source_duration_ms),
                audio_path: path.to_string_lossy().to_string(),
                source_start_ms: Some(0.0),
                volume: 1.0,
                normalize: Some(false),
                track_index: Some(0),
            });
        }
    }

    if let Some(ref mut src_audio) = app.project.editor.default_source_audio_track_settings {
        ui.add_space(8.0);
        ui.label(RichText::new("Recorded Source Audio").strong());
        ui.checkbox(&mut src_audio.system.muted, "Mute System Audio");
        ui.add(egui::Slider::new(&mut src_audio.system.volume, 0.0..=2.0).text("System Vol"));
        ui.checkbox(&mut src_audio.microphone.muted, "Mute Microphone");
        ui.add(egui::Slider::new(&mut src_audio.microphone.volume, 0.0..=2.0).text("Mic Vol"));
    }

    for region in &mut app.project.editor.audio_regions {
        ui.group(|ui| {
            ui.label(&region.audio_path);
            ui.add(egui::Slider::new(&mut region.volume, 0.0..=2.0).text("Volume"));
        });
    }
}

fn show_crop_tab(app: &mut RecoRaApp, ui: &mut egui::Ui) {
    let crop = &mut app.project.editor.crop_region;
    ui.add(egui::Slider::new(&mut crop.x, 0.0..=0.8).text("Crop Left"));
    ui.add(egui::Slider::new(&mut crop.y, 0.0..=0.8).text("Crop Top"));
    ui.add(egui::Slider::new(&mut crop.width, 0.2..=1.0).text("Crop Width"));
    ui.add(egui::Slider::new(&mut crop.height, 0.2..=1.0).text("Crop Height"));
    if ui.button("Reset Crop").clicked() {
        *crop = Default::default();
    }
}
