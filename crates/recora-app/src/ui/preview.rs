//! Live Studio Preview Canvas showing background gradient/wallpaper, drop shadow,
//! squircle-rounded video frame, spring zoom transform, smoothed cursor + click ripples,
//! annotations, webcam PiP, and active styled captions.

use crate::state::RecoRaApp;
use egui::{Align2, CentralPanel, Color32, FontId, Pos2, Rect, RichText, Rounding, Stroke, Vec2};
use recora_core::{AnnotationType, WebcamShape};
use recora_render::resolve_wallpaper_colors;
use recora_timeline::evaluate_camera_at;

pub fn show_preview_viewport(app: &mut RecoRaApp, ctx: &egui::Context) {
    let palette = app.palette;
    let projection = app.projection();
    let total_ms = projection.total_output_duration_ms.max(1000.0);
    let source_ms = projection
        .output_to_source_ms(app.playhead_ms)
        .unwrap_or(app.playhead_ms);

    let cursor_pose = app.cursor_telemetry.evaluate_pose(&app.project.editor, source_ms);
    let cursor_xy = cursor_pose.as_ref().map(|c| (c.x, c.y));
    let camera = evaluate_camera_at(&app.project.editor, source_ms, cursor_xy);

    CentralPanel::default().show(ctx, |ui| {
        ui.vertical(|ui| {
            // Subtle preview transport strip
            ui.horizontal(|ui| {
                let play_label = if app.is_playing { "Pause" } else { "Play" };
                if ui.button(play_label).clicked() {
                    app.is_playing = !app.is_playing;
                }
                if ui.button("Jump Start").clicked() {
                    app.playhead_ms = 0.0;
                }
                ui.label(
                    RichText::new(format!(
                        "{} / {}   Zoom {:.2}x",
                        format_tc(app.playhead_ms),
                        format_tc(total_ms),
                        camera.scale
                    ))
                    .monospace()
                    .color(palette.text_muted),
                );
            });
            ui.add_space(6.0);

            // Calculate fitted 16:9 / chosen aspect ratio preview stage
            let avail = ui.available_size();
            let target_aspect = app.project.editor.aspect_ratio.ratio(1920, 1080);
            let mut stage_w = avail.x.max(240.0);
            let mut stage_h = stage_w / target_aspect;
            if stage_h > avail.y - 8.0 {
                stage_h = (avail.y - 8.0).max(160.0);
                stage_w = stage_h * target_aspect;
            }

            let (outer_rect, _) = ui.allocate_exact_size(avail, egui::Sense::hover());
            let stage_rect = Rect::from_center_size(outer_rect.center(), Vec2::new(stage_w, stage_h));
            let painter = ui.painter_at(stage_rect);

            // 1. Background wallpaper gradient
            let (bg_a, bg_b, _) = resolve_wallpaper_colors(&app.project.editor.wallpaper);
            let col_a = Color32::from_rgb(
                (bg_a[0] * 255.0) as u8,
                (bg_a[1] * 255.0) as u8,
                (bg_a[2] * 255.0) as u8,
            );
            let col_b = Color32::from_rgb(
                (bg_b[0] * 255.0) as u8,
                (bg_b[1] * 255.0) as u8,
                (bg_b[2] * 255.0) as u8,
            );
            painter.rect_filled(stage_rect, Rounding::same(8.0), col_a);
            let lower_half = Rect::from_min_max(
                Pos2::new(stage_rect.min.x, stage_rect.center().y),
                stage_rect.max,
            );
            painter.rect_filled(lower_half, Rounding::same(8.0), col_b.linear_multiply(0.55));

            // 2. Video frame bounds after padding + drop shadow
            let pad_l = (app.project.editor.padding.left / 100.0).clamp(0.0, 0.4) * stage_rect.width();
            let pad_r = (app.project.editor.padding.right / 100.0).clamp(0.0, 0.4) * stage_rect.width();
            let pad_t = (app.project.editor.padding.top / 100.0).clamp(0.0, 0.4) * stage_rect.height();
            let pad_b = (app.project.editor.padding.bottom / 100.0).clamp(0.0, 0.4) * stage_rect.height();
            let frame_rect = Rect::from_min_max(
                Pos2::new(stage_rect.min.x + pad_l, stage_rect.min.y + pad_t),
                Pos2::new(stage_rect.max.x - pad_r, stage_rect.max.y - pad_b),
            );

            let radius = (app.project.editor.border_radius * 0.7).clamp(0.0, 36.0);
            if app.project.editor.shadow_intensity > 0.01 {
                let shadow_rect = frame_rect.translate(Vec2::new(0.0, 8.0)).expand(4.0);
                let alpha = (app.project.editor.shadow_intensity * 130.0) as u8;
                painter.rect_filled(
                    shadow_rect,
                    Rounding::same(radius + 2.0),
                    Color32::from_black_alpha(alpha),
                );
            }

            // 3. Video frame surface with camera zoom/pan projection
            let frame_painter = ui.painter_at(frame_rect);
            frame_painter.rect_filled(
                frame_rect,
                Rounding::same(radius),
                Color32::from_rgb(20, 24, 34),
            );
            frame_painter.rect_stroke(
                frame_rect,
                Rounding::same(radius),
                Stroke::new(1.0_f32, Color32::from_white_alpha(28)),
            );

            // Project normalized source coordinate through active camera zoom
            let project_pt = |nx: f32, ny: f32| -> Pos2 {
                let zx = (nx - camera.focus_x) * camera.scale + camera.focus_x;
                let zy = (ny - camera.focus_y) * camera.scale + camera.focus_y;
                Pos2::new(
                    frame_rect.min.x + zx * frame_rect.width(),
                    frame_rect.min.y + zy * frame_rect.height(),
                )
            };

            // Subtle reference window grid representing captured desktop frame
            let tl = project_pt(0.08, 0.12);
            let br = project_pt(0.92, 0.88);
            frame_painter.rect_filled(
                Rect::from_min_max(tl, br),
                Rounding::same(6.0),
                Color32::from_rgb(28, 34, 48),
            );
            frame_painter.text(
                project_pt(0.5, 0.48),
                Align2::CENTER_CENTER,
                &app.project.video_path,
                FontId::proportional(13.0),
                Color32::from_rgb(148, 163, 184),
            );

            // 4. Active annotations
            for ann in &app.project.editor.annotation_regions {
                if source_ms < ann.start_ms || source_ms > ann.end_ms {
                    continue;
                }
                let center = project_pt(ann.position.x / 100.0, ann.position.y / 100.0);
                let sz = Vec2::new(
                    (ann.size.width / 100.0) * frame_rect.width(),
                    (ann.size.height / 100.0) * frame_rect.height(),
                );
                let r = Rect::from_center_size(center, sz);
                match ann.r#type {
                    AnnotationType::Blur => {
                        frame_painter.rect_filled(
                            r,
                            Rounding::same(6.0),
                            Color32::from_rgba_unmultiplied(15, 23, 42, 220),
                        );
                    }
                    AnnotationType::Text => {
                        frame_painter.rect_filled(
                            r,
                            Rounding::same(6.0),
                            Color32::from_rgba_unmultiplied(37, 99, 235, 210),
                        );
                        frame_painter.text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            ann.text_content.as_deref().unwrap_or(&ann.content),
                            FontId::proportional(14.0),
                            Color32::WHITE,
                        );
                    }
                    AnnotationType::Figure | AnnotationType::Image => {
                        frame_painter.rect_stroke(
                            r,
                            Rounding::same(4.0),
                            Stroke::new(2.0_f32, palette.annotation_track),
                        );
                    }
                }
            }

            // 5. Smoothed cursor + click ripples
            if let Some(ref cur) = cursor_pose {
                for rip in &cur.ripples {
                    let pos = project_pt(rip.x, rip.y);
                    let r_px = (10.0 + rip.progress * 32.0) * rip.scale;
                    let a = ((1.0 - rip.progress) * rip.opacity * 255.0) as u8;
                    frame_painter.circle_stroke(
                        pos,
                        r_px,
                        Stroke::new(2.5_f32, Color32::from_rgba_unmultiplied(59, 130, 246, a)),
                    );
                }
                if cur.opacity > 0.02 {
                    let pos = project_pt(cur.x, cur.y);
                    let r = (cur.scale * 3.0).clamp(4.0, 18.0);
                    let a = (cur.opacity * 255.0) as u8;
                    frame_painter.circle_filled(pos, r, Color32::from_rgba_unmultiplied(255, 255, 255, a));
                    frame_painter.circle_stroke(
                        pos,
                        r,
                        Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(15, 23, 42, a)),
                    );
                }
            }

            // 6. Webcam PiP overlay
            if app.project.editor.webcam.enabled {
                let w_px = (app.project.editor.webcam.size / 100.0) * stage_rect.height() * 0.42;
                let margin = app.project.editor.webcam.margin.clamp(4.0, 64.0);
                let pip_center = Pos2::new(
                    stage_rect.max.x - margin - w_px * 0.5,
                    stage_rect.max.y - margin - w_px * 0.5,
                );
                let pip_rect = Rect::from_center_size(pip_center, Vec2::splat(w_px));
                let pip_round = match app.project.editor.webcam.shape.unwrap_or(WebcamShape::Circle) {
                    WebcamShape::Circle => w_px * 0.5,
                    WebcamShape::Squircle => app.project.editor.webcam.roundness,
                    WebcamShape::Rectangle => 6.0,
                };
                painter.rect_filled(pip_rect, Rounding::same(pip_round), Color32::from_rgb(30, 41, 59));
                painter.rect_stroke(
                    pip_rect,
                    Rounding::same(pip_round),
                    Stroke::new(2.0_f32, Color32::from_white_alpha(90)),
                );
                painter.text(
                    pip_center,
                    Align2::CENTER_CENTER,
                    "Webcam",
                    FontId::proportional(11.0),
                    Color32::from_rgb(203, 213, 225),
                );
            }

            // 7. Active Auto-Captions
            if app.project.editor.auto_caption_settings.enabled {
                if let Some(cue) = app
                    .project
                    .editor
                    .auto_captions
                    .iter()
                    .find(|c| source_ms >= c.start_ms && source_ms <= c.end_ms)
                {
                    let y_off = (app.project.editor.auto_caption_settings.bottom_offset / 100.0)
                        * stage_rect.height();
                    let pos = Pos2::new(stage_rect.center().x, stage_rect.max.y - 28.0 - y_off);
                    let bg_rect = Rect::from_center_size(pos, Vec2::new(stage_rect.width() * 0.52, 34.0));
                    painter.rect_filled(
                        bg_rect,
                        Rounding::same(app.project.editor.auto_caption_settings.box_radius),
                        Color32::from_black_alpha(190),
                    );
                    painter.text(
                        pos,
                        Align2::CENTER_CENTER,
                        &cue.text,
                        FontId::proportional(16.0),
                        Color32::WHITE,
                    );
                }
            }
        });
    });
}

fn format_tc(ms: f64) -> String {
    let total_ms = ms.max(0.0) as u64;
    let mins = (total_ms / 1000) / 60;
    let secs = (total_ms / 1000) % 60;
    let tenths = (total_ms % 1000) / 100;
    format!("{mins:02}:{secs:02}.{tenths}")
}
