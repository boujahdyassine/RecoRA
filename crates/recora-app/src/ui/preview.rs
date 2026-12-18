//! Live Studio Preview Canvas showing smooth linear wallpaper gradient, drop shadow,
//! real decoded Windows Media Foundation video frame with crop + spring camera zoom/pan,
//! crisp vector arrow cursor + click ripples, annotations, webcam PiP, and styled captions.

use crate::state::RecoRaApp;
use crate::theme::{primary_cta_button, secondary_box_button, status_badge};
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{
    Align2, CentralPanel, Color32, FontId, Margin, Pos2, Rect, RichText, Rounding, Shape, Stroke,
    Vec2,
};
use recora_core::{AnnotationType, CursorStyle, WebcamShape};
use recora_render::resolve_wallpaper_colors;
use recora_timeline::evaluate_camera_at;
use std::path::Path;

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

    let panel_frame = egui::Frame::none()
        .fill(palette.canvas_bg)
        .inner_margin(Margin::symmetric(14.0, 10.0));

    CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
        ui.vertical(|ui| {
            // Crisp boxed transport & telemetry strip
            egui::Frame::none()
                .fill(palette.panel_bg)
                .stroke(Stroke::new(1.0_f32, palette.hairline))
                .rounding(Rounding::same(0.0))
                .inner_margin(Margin::symmetric(10.0, 6.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let play_label = if app.is_playing { "Pause" } else { "Play" };
                        if ui.add(primary_cta_button(play_label, palette)).clicked() {
                            app.is_playing = !app.is_playing;
                        }
                        if ui.add(secondary_box_button("Start", palette)).clicked() {
                            app.playhead_ms = 0.0;
                        }
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "{} / {}",
                                format_tc(app.playhead_ms),
                                format_tc(total_ms)
                            ))
                            .monospace()
                            .strong()
                            .size(12.0)
                            .color(palette.text_primary),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (vw, vh) = app.video_dimensions;
                            if app.preview_texture.is_some() {
                                status_badge(
                                    ui,
                                    &format!("LIVE {vw}x{vh}"),
                                    palette.accent_blue_bg,
                                    palette.accent_blue_fg,
                                );
                            } else if Path::new(&app.project.video_path).exists() {
                                status_badge(
                                    ui,
                                    "DECODING",
                                    palette.accent_amber_bg,
                                    palette.accent_amber_fg,
                                );
                            } else {
                                status_badge(
                                    ui,
                                    "DEMO SCENE",
                                    palette.surface_alt,
                                    palette.text_muted,
                                );
                            }

                            ui.label(
                                RichText::new(format!("ZOOM {:.2}X", camera.scale))
                                    .monospace()
                                    .size(11.0)
                                    .color(palette.text_muted),
                            );
                        });
                    });
                });

            ui.add_space(10.0);

            // Calculate fitted aspect ratio preview stage
            let avail = ui.available_size();
            let (src_w, src_h) = app.video_dimensions;
            let target_aspect = app.project.editor.aspect_ratio.ratio(src_w, src_h);
            let mut stage_w = (avail.x - 4.0).max(240.0);
            let mut stage_h = stage_w / target_aspect;
            if stage_h > avail.y - 6.0 {
                stage_h = (avail.y - 6.0).max(160.0);
                stage_w = stage_h * target_aspect;
            }

            let (outer_rect, _) = ui.allocate_exact_size(avail, egui::Sense::hover());
            let stage_rect =
                Rect::from_center_size(outer_rect.center(), Vec2::new(stage_w, stage_h));
            let painter = ui.painter_at(stage_rect);

            // 1. Custom user wallpaper image (cover-fit) OR solid/gradient background
            if let Some(ref wp_tex) = app.wallpaper_texture {
                let (tw, th) = app.wallpaper_tex_dimensions;
                let uv = compute_cover_uv(tw, th, stage_rect.width(), stage_rect.height());
                painter.image(wp_tex.id(), stage_rect, uv, Color32::WHITE);
            } else {
                let (bg_a, bg_b, angle_deg) =
                    resolve_wallpaper_colors(&app.project.editor.wallpaper);
                paint_smooth_gradient(&painter, stage_rect, bg_a, bg_b, angle_deg);
            }
            painter.rect_stroke(
                stage_rect,
                Rounding::same(0.0),
                Stroke::new(1.0_f32, palette.hairline),
            );

            // 2. Fit video frame inside stage padding while preserving cropped source aspect ratio
            let pad_l =
                (app.project.editor.padding.left / 100.0).clamp(0.0, 0.42) * stage_rect.width();
            let pad_r =
                (app.project.editor.padding.right / 100.0).clamp(0.0, 0.42) * stage_rect.width();
            let pad_t =
                (app.project.editor.padding.top / 100.0).clamp(0.0, 0.42) * stage_rect.height();
            let pad_b =
                (app.project.editor.padding.bottom / 100.0).clamp(0.0, 0.42) * stage_rect.height();
            let inner_w = (stage_rect.width() - pad_l - pad_r).max(40.0);
            let inner_h = (stage_rect.height() - pad_t - pad_b).max(40.0);

            let crop = &app.project.editor.crop_region;
            let cropped_aspect = ((src_w.max(1) as f32) * crop.width.clamp(0.05, 1.0))
                / ((src_h.max(1) as f32) * crop.height.clamp(0.05, 1.0)).max(1.0);
            let inner_aspect = inner_w / inner_h.max(1.0);
            let (fit_w, fit_h) = if cropped_aspect > inner_aspect {
                (inner_w, inner_w / cropped_aspect)
            } else {
                (inner_h * cropped_aspect, inner_h)
            };
            let frame_min = Pos2::new(
                stage_rect.min.x + pad_l + (inner_w - fit_w) * 0.5,
                stage_rect.min.y + pad_t + (inner_h - fit_h) * 0.5,
            );
            let frame_rect = Rect::from_min_size(frame_min, Vec2::new(fit_w, fit_h));

            // Layered soft drop shadow
            let radius = (app.project.editor.border_radius * 0.6).clamp(0.0, 28.0);
            if app.project.editor.shadow_intensity > 0.01 {
                for (expand, y_off, mult) in [(10.0, 12.0, 0.35), (5.0, 6.0, 0.55), (2.0, 3.0, 0.7)]
                {
                    let sr = frame_rect
                        .translate(Vec2::new(0.0, y_off))
                        .expand(expand);
                    let alpha = (app.project.editor.shadow_intensity * 95.0 * mult) as u8;
                    painter.rect_filled(
                        sr,
                        Rounding::same(radius + expand * 0.4),
                        Color32::from_black_alpha(alpha),
                    );
                }
            }

            // 3. Video frame surface — REAL decoded Media Foundation texture when loaded!
            let frame_painter = ui.painter_at(frame_rect);
            let project_pt = |nx: f32, ny: f32| -> Pos2 {
                let zx = (nx - camera.focus_x) * camera.scale + camera.focus_x;
                let zy = (ny - camera.focus_y) * camera.scale + camera.focus_y;
                Pos2::new(
                    frame_rect.min.x + zx * frame_rect.width(),
                    frame_rect.min.y + zy * frame_rect.height(),
                )
            };

            if let Some(ref tex) = app.preview_texture {
                // Compute zoomed + cropped UV rect
                let zoom = camera.scale.max(1.0);
                let fx = camera.focus_x.clamp(0.0, 1.0);
                let fy = camera.focus_y.clamp(0.0, 1.0);
                let u0_c = ((0.0 - fx) / zoom + fx).clamp(0.0, 1.0);
                let u1_c = ((1.0 - fx) / zoom + fx).clamp(0.0, 1.0);
                let v0_c = ((0.0 - fy) / zoom + fy).clamp(0.0, 1.0);
                let v1_c = ((1.0 - fy) / zoom + fy).clamp(0.0, 1.0);

                let cx = crop.x.clamp(0.0, 0.95);
                let cy = crop.y.clamp(0.0, 0.95);
                let cw = crop.width.clamp(0.05, 1.0 - cx);
                let ch = crop.height.clamp(0.05, 1.0 - cy);

                let uv = Rect::from_min_max(
                    Pos2::new(cx + u0_c * cw, cy + v0_c * ch),
                    Pos2::new(cx + u1_c * cw, cy + v1_c * ch),
                );
                egui::Image::from_texture((tex.id(), frame_rect.size()))
                    .uv(uv)
                    .rounding(Rounding::same(radius))
                    .paint_at(ui, frame_rect);
                frame_painter.rect_stroke(
                    frame_rect,
                    Rounding::same(radius),
                    Stroke::new(1.0_f32, Color32::from_white_alpha(36)),
                );
            } else {
                // Crisp architectural placeholder/loading/error card
                frame_painter.rect_filled(
                    frame_rect,
                    Rounding::same(radius),
                    Color32::from_rgb(13, 13, 16),
                );
                frame_painter.rect_stroke(
                    frame_rect,
                    Rounding::same(radius),
                    Stroke::new(1.0_f32, palette.hairline),
                );

                // Subtle architectural grid inside demo frame
                let tl = project_pt(0.05, 0.08);
                let br = project_pt(0.95, 0.92);
                let inner = Rect::from_min_max(tl, br);
                frame_painter.rect_filled(inner, Rounding::same(0.0), Color32::from_rgb(18, 18, 22));
                frame_painter.rect_stroke(
                    inner,
                    Rounding::same(0.0),
                    Stroke::new(1.0_f32, Color32::from_rgb(38, 38, 46)),
                );

                let file_exists = Path::new(&app.project.video_path).exists();
                if let Some(err) = app.video_player.error_message() {
                    frame_painter.text(
                        frame_rect.center() - Vec2::new(0.0, 10.0),
                        Align2::CENTER_CENTER,
                        "VIDEO DECODE ERROR",
                        FontId::monospace(12.0),
                        palette.index_red,
                    );
                    frame_painter.text(
                        frame_rect.center() + Vec2::new(0.0, 12.0),
                        Align2::CENTER_CENTER,
                        err,
                        FontId::proportional(12.0),
                        palette.text_muted,
                    );
                } else if file_exists {
                    frame_painter.text(
                        frame_rect.center() - Vec2::new(0.0, 8.0),
                        Align2::CENTER_CENTER,
                        "DECODING VIDEO FRAME...",
                        FontId::monospace(12.0),
                        palette.accent_amber_fg,
                    );
                    frame_painter.text(
                        frame_rect.center() + Vec2::new(0.0, 12.0),
                        Align2::CENTER_CENTER,
                        &app.project.video_path,
                        FontId::monospace(10.5),
                        palette.text_muted,
                    );
                } else {
                    frame_painter.text(
                        project_pt(0.5, 0.44),
                        Align2::CENTER_CENTER,
                        "RECORA STUDIO PREVIEW",
                        FontId::monospace(14.0),
                        palette.text_primary,
                    );
                    frame_painter.text(
                        project_pt(0.5, 0.54),
                        Align2::CENTER_CENTER,
                        "Record your screen or open an MP4 / .recordly file to preview live video",
                        FontId::proportional(12.5),
                        palette.text_muted,
                    );
                }
            }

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
                            Rounding::same(0.0),
                            Color32::from_rgba_unmultiplied(9, 9, 11, 232),
                        );
                        frame_painter.rect_stroke(
                            r,
                            Rounding::same(0.0),
                            Stroke::new(1.0_f32, palette.hairline),
                        );
                        frame_painter.text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            "REDACTED",
                            FontId::monospace(10.0),
                            palette.text_muted,
                        );
                    }
                    AnnotationType::Text => {
                        frame_painter.rect_filled(
                            r,
                            Rounding::same(0.0),
                            Color32::from_rgba_unmultiplied(9, 9, 11, 235),
                        );
                        frame_painter.rect_stroke(
                            r,
                            Rounding::same(0.0),
                            Stroke::new(1.5_f32, Color32::WHITE),
                        );
                        frame_painter.text(
                            r.center(),
                            Align2::CENTER_CENTER,
                            ann.text_content.as_deref().unwrap_or(&ann.content),
                            FontId::proportional(13.5),
                            Color32::WHITE,
                        );
                    }
                    AnnotationType::Figure | AnnotationType::Image => {
                        frame_painter.rect_stroke(
                            r,
                            Rounding::same(0.0),
                            Stroke::new(2.0_f32, palette.accent_amber_fg),
                        );
                    }
                }
            }

            // 5. Smoothed vector arrow cursor + expanding click ripples
            if let Some(ref cur) = cursor_pose {
                for rip in &cur.ripples {
                    let pos = project_pt(rip.x, rip.y);
                    let r_px = (10.0 + rip.progress * 32.0) * rip.scale;
                    let a = ((1.0 - rip.progress) * rip.opacity * 255.0) as u8;
                    frame_painter.circle_stroke(
                        pos,
                        r_px,
                        Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(96, 165, 250, a)),
                    );
                }
                if cur.opacity > 0.02 {
                    let pos = project_pt(cur.x, cur.y);
                    let a = (cur.opacity * 255.0) as u8;
                    if app.project.editor.cursor_style == CursorStyle::Circle {
                        let r = (cur.scale * 3.0).clamp(4.0, 18.0);
                        frame_painter.circle_filled(
                            pos,
                            r,
                            Color32::from_rgba_unmultiplied(255, 255, 255, a),
                        );
                        frame_painter.circle_stroke(
                            pos,
                            r,
                            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(9, 9, 11, a)),
                        );
                    } else {
                        let size_px = (cur.scale * 8.5).clamp(14.0, 44.0);
                        paint_vector_arrow_cursor(
                            &frame_painter,
                            pos,
                            size_px,
                            cur.rotation_rad,
                            a,
                        );
                    }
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
                    WebcamShape::Rectangle => 0.0,
                };
                painter.rect_filled(
                    pip_rect,
                    Rounding::same(pip_round),
                    Color32::from_rgb(17, 17, 19),
                );
                painter.rect_stroke(
                    pip_rect,
                    Rounding::same(pip_round),
                    Stroke::new(1.5_f32, Color32::from_white_alpha(120)),
                );
                painter.text(
                    pip_center,
                    Align2::CENTER_CENTER,
                    "WEBCAM",
                    FontId::monospace(10.0),
                    palette.text_muted,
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
                    let bg_rect =
                        Rect::from_center_size(pos, Vec2::new(stage_rect.width() * 0.58, 34.0));
                    painter.rect_filled(
                        bg_rect,
                        Rounding::same(app.project.editor.auto_caption_settings.box_radius.min(4.0)),
                        Color32::from_rgba_unmultiplied(9, 9, 11, 224),
                    );
                    painter.rect_stroke(
                        bg_rect,
                        Rounding::same(app.project.editor.auto_caption_settings.box_radius.min(4.0)),
                        Stroke::new(1.0_f32, Color32::from_white_alpha(40)),
                    );
                    painter.text(
                        pos,
                        Align2::CENTER_CENTER,
                        &cue.text,
                        FontId::proportional(15.5),
                        Color32::WHITE,
                    );
                }
            }
        });
    });
}

fn paint_smooth_gradient(
    painter: &egui::Painter,
    rect: Rect,
    bg_a: [f32; 3],
    bg_b: [f32; 3],
    angle_deg: f32,
) {
    let rad = angle_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();

    let eval_col = |u: f32, v: f32| -> Color32 {
        let t = ((u - 0.5) * cos_a + (v - 0.5) * sin_a + 0.5).clamp(0.0, 1.0);
        let r = ((bg_a[0] + (bg_b[0] - bg_a[0]) * t) * 255.0).clamp(0.0, 255.0) as u8;
        let g = ((bg_a[1] + (bg_b[1] - bg_a[1]) * t) * 255.0).clamp(0.0, 255.0) as u8;
        let b = ((bg_a[2] + (bg_b[2] - bg_a[2]) * t) * 255.0).clamp(0.0, 255.0) as u8;
        Color32::from_rgb(r, g, b)
    };

    let mut mesh = Mesh::default();
    let corners = [
        (rect.left_top(), 0.0_f32, 0.0_f32),
        (rect.right_top(), 1.0_f32, 0.0_f32),
        (rect.right_bottom(), 1.0_f32, 1.0_f32),
        (rect.left_bottom(), 0.0_f32, 1.0_f32),
    ];
    for (pos, u, v) in corners {
        mesh.vertices.push(Vertex {
            pos,
            uv: WHITE_UV,
            color: eval_col(u, v),
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

fn paint_vector_arrow_cursor(
    painter: &egui::Painter,
    tip: Pos2,
    size: f32,
    sway_rad: f32,
    alpha: u8,
) {
    let cos_r = sway_rad.cos();
    let sin_r = sway_rad.sin();
    let xform = |lx: f32, ly: f32| -> Pos2 {
        let sx = lx * size;
        let sy = ly * size;
        Pos2::new(
            tip.x + sx * cos_r - sy * sin_r,
            tip.y + sx * sin_r + sy * cos_r,
        )
    };

    // 7-point crisp macOS/Windows arrow silhouette
    let pts = [
        xform(0.0, 0.0),   // 0: tip
        xform(0.0, 1.0),   // 1: left bottom
        xform(0.28, 0.74), // 2: left notch
        xform(0.45, 1.06), // 3: tail left
        xform(0.58, 0.99), // 4: tail right
        xform(0.42, 0.68), // 5: right notch
        xform(0.74, 0.68), // 6: right wing
    ];

    let fill = Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
    let mut mesh = Mesh::default();
    for &p in &pts {
        mesh.vertices.push(Vertex {
            pos: p,
            uv: WHITE_UV,
            color: fill,
        });
    }
    // 5 triangles triangulating the concave arrow polygon cleanly
    mesh.indices
        .extend_from_slice(&[0, 1, 2, 0, 2, 5, 0, 5, 6, 2, 3, 4, 2, 4, 5]);
    painter.add(Shape::mesh(mesh));
    painter.add(Shape::closed_line(
        pts.to_vec(),
        Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(9, 9, 11, alpha)),
    ));
}

fn compute_cover_uv(tex_w: u32, tex_h: u32, dst_w: f32, dst_h: f32) -> Rect {
    let src_aspect = (tex_w.max(1) as f32) / (tex_h.max(1) as f32);
    let dst_aspect = dst_w.max(1.0) / dst_h.max(1.0);
    if src_aspect > dst_aspect {
        let keep_u = (dst_aspect / src_aspect).clamp(0.05, 1.0);
        let pad_u = (1.0 - keep_u) * 0.5;
        Rect::from_min_max(Pos2::new(pad_u, 0.0), Pos2::new(1.0 - pad_u, 1.0))
    } else {
        let keep_v = (src_aspect / dst_aspect).clamp(0.05, 1.0);
        let pad_v = (1.0 - keep_v) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, pad_v), Pos2::new(1.0, 1.0 - pad_v))
    }
}

fn format_tc(ms: f64) -> String {
    let total_ms = ms.max(0.0) as u64;
    let mins = (total_ms / 1000) / 60;
    let secs = (total_ms / 1000) % 60;
    let tenths = (total_ms % 1000) / 100;
    format!("{mins:02}:{secs:02}.{tenths}")
}
