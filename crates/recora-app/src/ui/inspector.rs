//! Right-hand boxed Studio Inspector covering every editing category in ArtCraft aesthetic.

use crate::state::{InspectorTab, RecoRaApp};
use crate::theme::{
    boxed_frame, boxed_tab_button, primary_cta_button, secondary_box_button, section_heading,
    status_badge, StudioPalette,
};
use egui::{Margin, RichText, Rounding, ScrollArea, SidePanel, Stroke, Vec2};
use recora_core::{
    AnnotationPosition, AnnotationRegion, AnnotationSize, AnnotationTextStyle, AnnotationType,
    AspectRatio, AudioRegion, CaptionCue, CursorClickEffectStyle, CursorStyle, WebcamShape,
    ZoomDepth, ZoomFocus, ZoomRegion, ZoomTransitionEasing,
};
use recora_export::{export_srt, parse_srt, ModelDownloadProgress, WHISPER_MODELS};
use recora_timeline::auto_generate_zoom_regions;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub fn show_inspector(app: &mut RecoRaApp, ctx: &egui::Context) {
    let palette = app.palette;
    let panel_frame = egui::Frame::none()
        .fill(palette.canvas_bg)
        .stroke(Stroke::new(1.0_f32, palette.hairline))
        .rounding(Rounding::same(0.0))
        .inner_margin(Margin::symmetric(12.0, 10.0));

    SidePanel::right("recora_inspector")
        .frame(panel_frame)
        .resizable(true)
        .default_width(330.0)
        .min_width(290.0)
        .max_width(440.0)
        .show(ctx, |ui| {
            // Crisp 2x4 boxed tab matrix
            let tab_rows = [
                [
                    (InspectorTab::Scene, "Scene"),
                    (InspectorTab::Cursor, "Cursor"),
                    (InspectorTab::Zoom, "Zoom"),
                    (InspectorTab::Webcam, "Webcam"),
                ],
                [
                    (InspectorTab::Annotations, "Annotate"),
                    (InspectorTab::Captions, "Captions"),
                    (InspectorTab::Audio, "Audio"),
                    (InspectorTab::Crop, "Crop"),
                ],
            ];
            let avail_w = ui.available_width();
            let col_w = ((avail_w - 12.0) / 4.0).max(60.0);

            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for row in tab_rows {
                ui.horizontal(|ui| {
                    for (tab, label) in row {
                        let btn = boxed_tab_button(label, app.inspector_tab == tab, palette)
                            .min_size(Vec2::new(col_w, 26.0));
                        if ui.add(btn).clicked() {
                            app.inspector_tab = tab;
                        }
                    }
                });
            }

            ui.add_space(10.0);

            ScrollArea::vertical().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                match app.inspector_tab {
                    InspectorTab::Scene => show_scene_tab(app, ui, palette),
                    InspectorTab::Cursor => show_cursor_tab(app, ui, palette),
                    InspectorTab::Zoom => show_zoom_tab(app, ui, palette),
                    InspectorTab::Webcam => show_webcam_tab(app, ui, palette),
                    InspectorTab::Annotations => show_annotations_tab(app, ui, palette),
                    InspectorTab::Captions => show_captions_tab(app, ui, palette),
                    InspectorTab::Audio => show_audio_tab(app, ui, palette),
                    InspectorTab::Crop => show_crop_tab(app, ui, palette),
                }
                ui.add_space(12.0);
            });
        });
}

fn parse_hex_rgb(raw: &str) -> [u8; 3] {
    if let Some(hex) = raw.trim().strip_prefix('#') {
        if hex.len() == 6 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..2], 16),
                u8::from_str_radix(&hex[2..4], 16),
                u8::from_str_radix(&hex[4..6], 16),
            ) {
                return [r, g, b];
            }
        }
    }
    [9, 9, 11]
}

fn show_scene_tab(app: &mut RecoRaApp, ui: &mut egui::Ui, palette: StudioPalette) {
    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "01", "Aspect Ratio", palette);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (ratio, label) in [
                (AspectRatio::Ratio16x9, "16:9"),
                (AspectRatio::Ratio9x16, "9:16"),
                (AspectRatio::Ratio1x1, "1:1"),
                (AspectRatio::Ratio4x3, "4:3"),
                (AspectRatio::Ratio4x5, "4:5"),
                (AspectRatio::Auto, "Auto"),
            ] {
                if ui
                    .add(boxed_tab_button(
                        label,
                        app.project.editor.aspect_ratio == ratio,
                        palette,
                    ))
                    .clicked()
                {
                    app.push_undo_snapshot();
                    app.project.editor.aspect_ratio = ratio;
                }
            }
        });
    });

    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "02", "Custom Background", palette);
        ui.spacing_mut().item_spacing.y = 6.0;

        // Primary CTA: let user pick any local PNG/JPG/WebP/BMP image
        let add_btn = primary_cta_button("+ Add Wallpaper Image...", palette)
            .min_size(Vec2::new(ui.available_width(), 28.0));
        if ui.add(add_btn).clicked() {
            app.browse_custom_wallpaper();
        }

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui
                .add(secondary_box_button("Windows Desktop", palette))
                .clicked()
            {
                if let Some(p) = recora_capture::get_windows_desktop_wallpaper() {
                    app.push_undo_snapshot();
                    app.project.editor.wallpaper = p.to_string_lossy().to_string();
                    app.settings.add_custom_wallpaper(p);
                    let _ = app.settings.save();
                    app.loaded_wallpaper_key.clear();
                    app.set_status("Applied Windows desktop wallpaper");
                } else {
                    app.set_status("Could not locate Windows desktop wallpaper");
                }
            }

            if ui.add(secondary_box_button("Reset Dark", palette)).clicked() {
                app.push_undo_snapshot();
                app.project.editor.wallpaper = "#09090b".to_string();
                app.loaded_wallpaper_key.clear();
            }
        });

        // Solid background color picker
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let mut rgb = parse_hex_rgb(&app.project.editor.wallpaper);
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                app.project.editor.wallpaper =
                    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
                app.loaded_wallpaper_key.clear();
            }
            ui.label(
                RichText::new("Solid Background Color")
                    .monospace()
                    .size(11.0)
                    .color(palette.text_muted),
            );
        });

        // Show currently active custom image path
        let active_wp = app.project.editor.wallpaper.clone();
        if !active_wp.starts_with('#') && Path::new(&active_wp).is_file() {
            let file_label = Path::new(&active_wp)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(&active_wp);
            ui.horizontal(|ui| {
                status_badge(
                    ui,
                    "ACTIVE IMAGE",
                    palette.accent_green_bg,
                    palette.accent_green_fg,
                );
                ui.label(
                    RichText::new(file_label)
                        .monospace()
                        .size(10.5)
                        .color(palette.text_primary),
                );
            });
        }

        // User's own saved custom wallpaper library
        if !app.settings.custom_wallpapers.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new("YOUR WALLPAPERS")
                    .monospace()
                    .size(10.0)
                    .color(palette.text_muted),
            );
            let mut select_wp: Option<PathBuf> = None;
            let mut remove_wp: Option<PathBuf> = None;
            for wp_path in &app.settings.custom_wallpapers {
                let path_str = wp_path.to_string_lossy();
                let is_active = app.project.editor.wallpaper == path_str;
                let fname = wp_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("wallpaper");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let w = (ui.available_width() - 28.0).max(80.0);
                    let btn = boxed_tab_button(fname, is_active, palette)
                        .min_size(Vec2::new(w, 24.0));
                    if ui.add(btn).clicked() {
                        select_wp = Some(wp_path.clone());
                    }
                    if ui
                        .add(secondary_box_button("X", palette).min_size(Vec2::new(24.0, 24.0)))
                        .clicked()
                    {
                        remove_wp = Some(wp_path.clone());
                    }
                });
            }
            if let Some(p) = select_wp {
                app.push_undo_snapshot();
                app.project.editor.wallpaper = p.to_string_lossy().to_string();
                app.loaded_wallpaper_key.clear();
            }
            if let Some(p) = remove_wp {
                if app.project.editor.wallpaper == p.to_string_lossy() {
                    app.project.editor.wallpaper = "#09090b".to_string();
                    app.loaded_wallpaper_key.clear();
                }
                app.settings.remove_custom_wallpaper(&p);
                let _ = app.settings.save();
            }
        }
    });

    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "03", "Frame Geometry & Shadow", palette);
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
            egui::Slider::new(&mut app.project.editor.border_radius, 0.0..=48.0)
                .text("Corner Radius"),
        );
        ui.add(
            egui::Slider::new(&mut app.project.editor.shadow_intensity, 0.0..=1.0)
                .text("Drop Shadow"),
        );
        ui.add(
            egui::Slider::new(&mut app.project.editor.background_blur, 0.0..=1.0)
                .text("Backdrop Blur"),
        );
    });
}

fn show_cursor_tab(app: &mut RecoRaApp, ui: &mut egui::Ui, palette: StudioPalette) {
    let ed = &mut app.project.editor;
    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "01", "Pointer Style & Visibility", palette);
        ui.checkbox(&mut ed.show_cursor, "Show Smoothed Cursor");
        ui.checkbox(&mut ed.always_use_pointer_cursor, "Always Use Arrow Pointer");
        ui.checkbox(&mut ed.loop_cursor, "Loop Cursor Seam");
        ui.checkbox(&mut ed.cursor_idle_hide.enabled, "Auto-Hide When Idle");

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (style, lbl) in [
                (CursorStyle::Tahoe, "Tahoe"),
                (CursorStyle::Windows, "Win10"),
                (CursorStyle::Macos, "macOS"),
                (CursorStyle::Circle, "Circle"),
                (CursorStyle::Classic, "Classic"),
            ] {
                if ui
                    .add(boxed_tab_button(lbl, ed.cursor_style == style, palette))
                    .clicked()
                {
                    ed.cursor_style = style;
                }
            }
        });
    });

    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "02", "Spring Physics", palette);
        ui.add(egui::Slider::new(&mut ed.cursor_size, 1.0..=6.0).text("Size"));
        ui.add(egui::Slider::new(&mut ed.cursor_smoothing, 0.0..=1.0).text("Smoothing"));
        ui.add(egui::Slider::new(&mut ed.cursor_sway, 0.0..=1.5).text("Velocity Sway"));
        ui.add(egui::Slider::new(&mut ed.cursor_motion_blur, 0.0..=1.0).text("Motion Blur"));
        ui.add(egui::Slider::new(&mut ed.cursor_click_bounce, 0.0..=5.0).text("Click Bounce"));
    });

    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "03", "Click Ripple Effect", palette);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (eff, lbl) in [
                (CursorClickEffectStyle::None, "None"),
                (CursorClickEffectStyle::Ring, "Ring"),
                (CursorClickEffectStyle::Pulse, "Pulse"),
                (CursorClickEffectStyle::Ripple, "Ripple"),
                (CursorClickEffectStyle::Spotlight, "Spot"),
            ] {
                if ui
                    .add(boxed_tab_button(
                        lbl,
                        ed.cursor_click_effect == eff,
                        palette,
                    ))
                    .clicked()
                {
                    ed.cursor_click_effect = eff;
                }
            }
        });
        ui.add_space(4.0);
        ui.add(egui::Slider::new(&mut ed.cursor_click_effect_scale, 0.5..=2.0).text("Scale"));
        ui.add(egui::Slider::new(&mut ed.cursor_click_effect_opacity, 0.0..=1.0).text("Opacity"));
    });
}

fn show_zoom_tab(app: &mut RecoRaApp, ui: &mut egui::Ui, palette: StudioPalette) {
    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "01", "Zoom Actions & Easing", palette);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui.add(primary_cta_button("+ Add Zoom", palette)).clicked() {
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
            if ui
                .add(secondary_box_button("Auto-Zoom Clicks", palette))
                .clicked()
            {
                app.push_undo_snapshot();
                let auto = auto_generate_zoom_regions(
                    &app.cursor_telemetry.clicks,
                    app.source_duration_ms,
                    ZoomDepth::D3,
                );
                let count = auto.len();
                app.selected_zoom_id = auto.first().map(|z| z.id.clone());
                app.project.editor.zoom_regions = auto;
                app.set_status(format!("Generated {count} automatic zoom regions"));
            }
        });

        ui.add_space(6.0);
        let ed = &mut app.project.editor;
        ui.checkbox(&mut ed.connect_zooms, "Smooth Connected Zooms");
        ui.add(egui::Slider::new(&mut ed.zoom_motion_blur, 0.0..=1.0).text("Motion Blur"));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (e, lbl) in [
                (ZoomTransitionEasing::Recordly, "Spring"),
                (ZoomTransitionEasing::Glide, "Glide"),
                (ZoomTransitionEasing::Smooth, "Smooth"),
                (ZoomTransitionEasing::Snappy, "Snappy"),
                (ZoomTransitionEasing::Linear, "Linear"),
            ] {
                if ui
                    .add(boxed_tab_button(lbl, ed.zoom_in_easing == e, palette))
                    .clicked()
                {
                    ed.zoom_in_easing = e;
                }
            }
        });
    });

    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "02", "Active Zoom Region", palette);
        if app.project.editor.zoom_regions.is_empty() {
            ui.label(
                RichText::new("No zoom regions yet. Click + ADD ZOOM at playhead.")
                    .monospace()
                    .size(11.0)
                    .color(palette.text_muted),
            );
            return;
        }

        // Quick region selector row
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for z in &app.project.editor.zoom_regions {
                let active = app.selected_zoom_id.as_deref() == Some(z.id.as_str());
                if ui
                    .add(boxed_tab_button(
                        &format!("{} ({:.1}x)", z.id, z.depth.scale()),
                        active,
                        palette,
                    ))
                    .clicked()
                {
                    app.selected_zoom_id = Some(z.id.clone());
                    app.playhead_ms = z.start_ms + 100.0;
                }
            }
        });

        ui.add_space(6.0);
        let mut delete_selected = false;
        if let Some(ref sel_id) = app.selected_zoom_id.clone() {
            if let Some(z) = app
                .project
                .editor
                .zoom_regions
                .iter_mut()
                .find(|r| &r.id == sel_id)
            {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for (d, lbl) in [
                        (ZoomDepth::D1, "1.25x"),
                        (ZoomDepth::D2, "1.5x"),
                        (ZoomDepth::D3, "1.8x"),
                        (ZoomDepth::D4, "2.2x"),
                        (ZoomDepth::D5, "3.5x"),
                    ] {
                        if ui.add(boxed_tab_button(lbl, z.depth == d, palette)).clicked() {
                            z.depth = d;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.add(egui::Slider::new(&mut z.focus.cx, 0.0..=1.0).text("Focus X"));
                ui.add(egui::Slider::new(&mut z.focus.cy, 0.0..=1.0).text("Focus Y"));
                ui.checkbox(&mut z.follow_cursor, "Follow Cursor Dynamically");
                ui.add_space(4.0);
                if ui
                    .add(secondary_box_button("Delete Zoom Region", palette))
                    .clicked()
                {
                    delete_selected = true;
                }
            }
        }
        if delete_selected {
            if let Some(sel_id) = app.selected_zoom_id.take() {
                app.push_undo_snapshot();
                app.project.editor.zoom_regions.retain(|z| z.id != sel_id);
                app.selected_zoom_id = app
                    .project
                    .editor
                    .zoom_regions
                    .first()
                    .map(|z| z.id.clone());
            }
        }
    });
}

fn show_webcam_tab(app: &mut RecoRaApp, ui: &mut egui::Ui, palette: StudioPalette) {
    let cam = &mut app.project.editor.webcam;
    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "01", "Webcam PiP Overlay", palette);
        ui.checkbox(&mut cam.enabled, "Enable Webcam PiP Overlay");
        ui.checkbox(&mut cam.mirror, "Mirror Horizontally");
        ui.checkbox(&mut cam.react_to_zoom, "Scale Down During Zoom");

        ui.add_space(6.0);
        let mut shape = cam.shape.unwrap_or(WebcamShape::Circle);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (s, lbl) in [
                (WebcamShape::Circle, "Circle"),
                (WebcamShape::Squircle, "Squircle"),
                (WebcamShape::Rectangle, "Box"),
            ] {
                if ui.add(boxed_tab_button(lbl, shape == s, palette)).clicked() {
                    shape = s;
                }
            }
        });
        cam.shape = Some(shape);

        ui.add_space(6.0);
        ui.add(egui::Slider::new(&mut cam.size, 20.0..=90.0).text("Size %"));
        ui.add(egui::Slider::new(&mut cam.roundness, 0.0..=48.0).text("Roundness"));
        ui.add(egui::Slider::new(&mut cam.margin, 0.0..=64.0).text("Margin"));
        ui.add(egui::Slider::new(&mut cam.shadow, 0.0..=1.0).text("Shadow"));
    });
}

fn show_annotations_tab(app: &mut RecoRaApp, ui: &mut egui::Ui, palette: StudioPalette) {
    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "01", "Add Callout or Redaction", palette);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui
                .add(primary_cta_button("+ Text Callout", palette))
                .clicked()
            {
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
                    size: AnnotationSize {
                        width: 28.0,
                        height: 11.0,
                    },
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
            if ui
                .add(secondary_box_button("+ Blur Redact", palette))
                .clicked()
            {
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
                    size: AnnotationSize {
                        width: 24.0,
                        height: 14.0,
                    },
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
    });

    let mut remove_idx = None;
    for (idx, ann) in app.project.editor.annotation_regions.iter_mut().enumerate() {
        boxed_frame(palette).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{:?} / {}", ann.r#type, ann.id).to_uppercase())
                        .monospace()
                        .strong()
                        .size(11.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(secondary_box_button("Delete", palette)).clicked() {
                        remove_idx = Some(idx);
                    }
                });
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

fn show_captions_tab(app: &mut RecoRaApp, ui: &mut egui::Ui, palette: StudioPalette) {
    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "01", "Caption Styling", palette);
        ui.checkbox(
            &mut app.project.editor.auto_caption_settings.enabled,
            "Show Styled Captions",
        );
        ui.add(
            egui::Slider::new(
                &mut app.project.editor.auto_caption_settings.font_size,
                16.0..=64.0,
            )
            .text("Font Size"),
        );
        ui.add(
            egui::Slider::new(
                &mut app.project.editor.auto_caption_settings.bottom_offset,
                0.0..=30.0,
            )
            .text("Bottom Offset %"),
        );
    });

    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "02", "Local Whisper Models", palette);
        for model in WHISPER_MODELS {
            let model_path = app.settings.whisper_models_dir.join(model.filename);
            let exists = model_path.exists();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{} ({:.0} MB)",
                        model.label,
                        model.approx_bytes as f64 / (1024.0 * 1024.0)
                    ))
                    .monospace()
                    .size(11.0),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if exists {
                        status_badge(
                            ui,
                            "READY",
                            palette.accent_green_bg,
                            palette.accent_green_fg,
                        );
                    } else if ui.add(secondary_box_button("Download", palette)).clicked() {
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
            });
        }
        if let Some(ref prog) = app.model_download_progress {
            ui.add(egui::ProgressBar::new(prog.fraction()).show_percentage());
        }
        if let Ok(guard) = app.model_download_status.lock() {
            if let Some(ref msg) = *guard {
                ui.label(RichText::new(msg).monospace().size(10.5));
            }
        }
    });

    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "03", "Subtitle Cues (SRT / VTT)", palette);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ui.add(primary_cta_button("+ Cue", palette)).clicked() {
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
            if ui.add(secondary_box_button("Import SRT", palette)).clicked() {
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
            if ui.add(secondary_box_button("Export SRT", palette)).clicked() {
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
        let mut remove_cue = None;
        for (idx, cue) in app.project.editor.auto_captions.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut cue.text);
                if ui.add(secondary_box_button("X", palette)).clicked() {
                    remove_cue = Some(idx);
                }
            });
        }
        if let Some(i) = remove_cue {
            app.project.editor.auto_captions.remove(i);
        }
    });
}

fn show_audio_tab(app: &mut RecoRaApp, ui: &mut egui::Ui, palette: StudioPalette) {
    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "01", "Recorded Source Audio", palette);
        if let Some(ref mut src_audio) = app.project.editor.default_source_audio_track_settings {
            ui.checkbox(&mut src_audio.system.muted, "Mute System Audio");
            ui.add(egui::Slider::new(&mut src_audio.system.volume, 0.0..=2.0).text("System Vol"));
            ui.checkbox(&mut src_audio.microphone.muted, "Mute Microphone");
            ui.add(egui::Slider::new(&mut src_audio.microphone.volume, 0.0..=2.0).text("Mic Vol"));
        }
    });

    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "02", "Audio Overlay Tracks", palette);
        if ui
            .add(primary_cta_button("+ Add Audio Track", palette))
            .clicked()
        {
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
        ui.add_space(6.0);
        for region in &mut app.project.editor.audio_regions {
            ui.label(
                RichText::new(&region.audio_path)
                    .monospace()
                    .size(10.5)
                    .color(palette.text_muted),
            );
            ui.add(egui::Slider::new(&mut region.volume, 0.0..=2.0).text("Volume"));
        }
    });
}

fn show_crop_tab(app: &mut RecoRaApp, ui: &mut egui::Ui, palette: StudioPalette) {
    let crop = &mut app.project.editor.crop_region;
    boxed_frame(palette).show(ui, |ui| {
        section_heading(ui, "01", "Source Frame Crop", palette);
        ui.add(egui::Slider::new(&mut crop.x, 0.0..=0.8).text("Left"));
        ui.add(egui::Slider::new(&mut crop.y, 0.0..=0.8).text("Top"));
        ui.add(egui::Slider::new(&mut crop.width, 0.2..=1.0).text("Width"));
        ui.add(egui::Slider::new(&mut crop.height, 0.2..=1.0).text("Height"));
        ui.add_space(6.0);
        if ui.add(secondary_box_button("Reset Crop", palette)).clicked() {
            *crop = Default::default();
        }
    });
}
