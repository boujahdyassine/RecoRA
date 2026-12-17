//! Bottom Multi-Track Timeline Editor with timecode ruler, scrubbing playhead,
//! clip splitting/speed controls, zoom blocks, annotations, audio overlays, and captions.

use crate::state::RecoRaApp;
use egui::{Align2, Color32, FontId, Pos2, Rect, Rounding, Sense, Stroke, TopBottomPanel, Vec2};
use recora_core::{ZoomDepth, ZoomFocus, ZoomRegion};
use recora_timeline::split_clip_at;

pub fn show_timeline(app: &mut RecoRaApp, ctx: &egui::Context) {
    let palette = app.palette;
    let projection = app.projection();
    let total_ms = projection.total_output_duration_ms.max(1000.0);

    TopBottomPanel::bottom("recora_timeline")
        .resizable(true)
        .default_height(220.0)
        .min_height(170.0)
        .max_height(360.0)
        .show(ctx, |ui| {
            // Timeline toolbar
            ui.horizontal(|ui| {
                if ui.button("Split Clip (S)").clicked() {
                    let next_id = format!("clip-{}", app.project.editor.clip_regions.len() + 1);
                    if let Some(updated) =
                        split_clip_at(&app.project.editor.clip_regions, app.playhead_ms, next_id)
                    {
                        app.push_undo_snapshot();
                        app.project.editor.clip_regions = updated;
                        app.set_status("Split clip at playhead");
                    }
                }
                if ui.button("+ Zoom (Z)").clicked() {
                    app.push_undo_snapshot();
                    let id = format!("zoom-{}", app.project.editor.zoom_regions.len() + 1);
                    let start = app.playhead_ms;
                    app.project.editor.zoom_regions.push(ZoomRegion {
                        id: id.clone(),
                        start_ms: start,
                        end_ms: (start + 2400.0).min(app.source_duration_ms),
                        depth: ZoomDepth::D3,
                        focus: ZoomFocus::default(),
                        follow_cursor: false,
                        easing: None,
                    });
                    app.selected_zoom_id = Some(id);
                }
                if ui.button("Reset Clips").clicked() {
                    app.push_undo_snapshot();
                    app.project.editor.clip_regions = vec![recora_core::ClipRegion {
                        id: "clip-1".into(),
                        start_ms: 0.0,
                        end_ms: app.source_duration_ms,
                        source_start_ms: Some(0.0),
                        speed: 1.0,
                    }];
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::Slider::new(&mut app.timeline_zoom, 0.5..=4.0).text("Scale"));
                });
            });
            ui.separator();

            // Multi-track canvas
            let label_w = 88.0_f32;
            let row_h = 28.0_f32;
            let ruler_h = 22.0_f32;
            let avail = ui.available_size();
            let canvas_h = (ruler_h + row_h * 5.0_f32 + 16.0_f32).max(avail.y);
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(avail.x.max(300.0), canvas_h), Sense::click_and_drag());

            let track_x0 = rect.min.x + label_w;
            let track_w = (rect.width() - label_w - 8.0).max(120.0);

            // Scrub playhead on click or drag inside tracks/ruler
            if response.clicked() || response.dragged() {
                if let Some(pos) = response.interact_pointer_pos() {
                    if pos.x >= track_x0 {
                        let frac = ((pos.x - track_x0) / track_w).clamp(0.0, 1.0);
                        app.playhead_ms = (frac as f64) * total_ms;
                    }
                }
            }

            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, Rounding::same(4.0), palette.canvas_bg);

            // Time ruler ticks
            let tick_count = 10;
            for i in 0..=tick_count {
                let frac = i as f32 / tick_count as f32;
                let x = track_x0 + frac * track_w;
                let ms = (frac as f64) * total_ms;
                painter.line_segment(
                    [Pos2::new(x, rect.min.y + ruler_h - 6.0), Pos2::new(x, rect.min.y + ruler_h)],
                    Stroke::new(1.0_f32, palette.hairline),
                );
                painter.text(
                    Pos2::new(x + 2.0, rect.min.y + 4.0),
                    Align2::LEFT_TOP,
                    format!("{:.1}s", ms / 1000.0),
                    FontId::monospace(10.0),
                    palette.text_muted,
                );
            }

            let tracks = ["Video Clips", "Zoom", "Annotations", "Audio", "Captions"];
            for (row_idx, name) in tracks.iter().enumerate() {
                let y = rect.min.y + ruler_h + (row_idx as f32) * (row_h + 3.0);
                let row_rect = Rect::from_min_size(Pos2::new(track_x0, y), Vec2::new(track_w, row_h));
                painter.rect_filled(row_rect, Rounding::same(4.0), palette.panel_bg);
                painter.text(
                    Pos2::new(rect.min.x + 8.0, y + row_h * 0.5),
                    Align2::LEFT_CENTER,
                    *name,
                    FontId::proportional(11.5),
                    palette.text_muted,
                );
            }

            let ms_to_x = |ms: f64| -> f32 {
                track_x0 + ((ms / total_ms).clamp(0.0, 1.0) as f32) * track_w
            };

            // Row 0: Projected Video Clips
            let y0 = rect.min.y + ruler_h;
            for seg in &projection.segments {
                let r = Rect::from_min_max(
                    Pos2::new(ms_to_x(seg.output_start_ms) + 1.0, y0 + 2.0),
                    Pos2::new(ms_to_x(seg.output_end_ms) - 1.0, y0 + row_h - 2.0),
                );
                painter.rect_filled(r, Rounding::same(4.0), palette.clip_track);
                painter.text(
                    r.left_center() + Vec2::new(6.0, 0.0),
                    Align2::LEFT_CENTER,
                    format!("{} ({:.2}x)", seg.clip_id, seg.speed),
                    FontId::proportional(11.0),
                    Color32::WHITE,
                );
            }

            // Row 1: Zoom regions
            let y1 = rect.min.y + ruler_h + (row_h + 3.0);
            for z in &app.project.editor.zoom_regions {
                let r = Rect::from_min_max(
                    Pos2::new(ms_to_x(z.start_ms), y1 + 3.0),
                    Pos2::new(ms_to_x(z.end_ms).max(ms_to_x(z.start_ms) + 12.0), y1 + row_h - 3.0),
                );
                painter.rect_filled(r, Rounding::same(4.0), palette.zoom_track);
                painter.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    format!("{:.1}x", z.depth.scale()),
                    FontId::proportional(10.5),
                    Color32::WHITE,
                );
            }

            // Row 2: Annotations
            let y2 = rect.min.y + ruler_h + 2.0 * (row_h + 3.0);
            for a in &app.project.editor.annotation_regions {
                let r = Rect::from_min_max(
                    Pos2::new(ms_to_x(a.start_ms), y2 + 3.0),
                    Pos2::new(ms_to_x(a.end_ms).max(ms_to_x(a.start_ms) + 10.0), y2 + row_h - 3.0),
                );
                painter.rect_filled(r, Rounding::same(4.0), palette.annotation_track);
            }

            // Row 3: Audio overlays
            let y3 = rect.min.y + ruler_h + 3.0 * (row_h + 3.0);
            for au in &app.project.editor.audio_regions {
                let r = Rect::from_min_max(
                    Pos2::new(ms_to_x(au.start_ms), y3 + 3.0),
                    Pos2::new(ms_to_x(au.end_ms).max(ms_to_x(au.start_ms) + 10.0), y3 + row_h - 3.0),
                );
                painter.rect_filled(r, Rounding::same(4.0), palette.audio_track);
            }

            // Row 4: Captions
            let y4 = rect.min.y + ruler_h + 4.0 * (row_h + 3.0);
            for cap in &app.project.editor.auto_captions {
                let r = Rect::from_min_max(
                    Pos2::new(ms_to_x(cap.start_ms), y4 + 3.0),
                    Pos2::new(ms_to_x(cap.end_ms).max(ms_to_x(cap.start_ms) + 10.0), y4 + row_h - 3.0),
                );
                painter.rect_filled(r, Rounding::same(4.0), palette.caption_track);
            }

            // Playhead vertical indicator
            let px = ms_to_x(app.playhead_ms);
            painter.line_segment(
                [Pos2::new(px, rect.min.y), Pos2::new(px, rect.max.y)],
                Stroke::new(2.0_f32, palette.accent),
            );
            painter.circle_filled(Pos2::new(px, rect.min.y + 6.0), 5.0, palette.accent);
        });
}
