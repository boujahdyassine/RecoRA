//! Bottom Multi-Track Timeline Editor in sharp ArtCraft boxed aesthetic:
//! timecode ruler, scrubbing playhead, clip splitting & speed cycling, clickable zoom blocks,
//! annotations, audio overlays, and captions.

use crate::state::{InspectorTab, RecoRaApp};
use crate::theme::secondary_box_button;
use egui::{
    Align2, Color32, FontId, Margin, Pos2, Rect, Rounding, Sense, Stroke, TopBottomPanel, Vec2,
};
use recora_core::{ZoomDepth, ZoomFocus, ZoomRegion};
use recora_timeline::split_clip_at;

pub fn show_timeline(app: &mut RecoRaApp, ctx: &egui::Context) {
    let palette = app.palette;
    let projection = app.projection();
    let total_ms = projection.total_output_duration_ms.max(1000.0);

    let panel_frame = egui::Frame::none()
        .fill(palette.canvas_bg)
        .stroke(Stroke::new(1.0_f32, palette.hairline))
        .rounding(Rounding::same(0.0))
        .inner_margin(Margin::symmetric(12.0, 8.0));

    TopBottomPanel::bottom("recora_timeline")
        .frame(panel_frame)
        .resizable(true)
        .default_height(225.0)
        .min_height(175.0)
        .max_height(360.0)
        .show(ctx, |ui| {
            // Sharp boxed timeline toolbar
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui.add(secondary_box_button("Split Clip [S]", palette)).clicked() {
                    let next_id = format!("clip-{}", app.project.editor.clip_regions.len() + 1);
                    if let Some(updated) =
                        split_clip_at(&app.project.editor.clip_regions, app.playhead_ms, next_id)
                    {
                        app.push_undo_snapshot();
                        app.project.editor.clip_regions = updated;
                        app.set_status("Split clip at playhead");
                    }
                }
                if ui.add(secondary_box_button("+ Zoom [Z]", palette)).clicked() {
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
                    app.inspector_tab = InspectorTab::Zoom;
                }

                // Cycle speed of clip under playhead
                let active_speed = projection
                    .segments
                    .iter()
                    .find(|s| {
                        app.playhead_ms >= s.output_start_ms && app.playhead_ms <= s.output_end_ms
                    })
                    .map(|s| s.speed)
                    .unwrap_or(1.0);
                if ui
                    .add(secondary_box_button(
                        &format!("Speed {active_speed:.2}x"),
                        palette,
                    ))
                    .clicked()
                {
                    let next_speed = if active_speed < 0.75 {
                        1.0
                    } else if active_speed < 1.25 {
                        1.5
                    } else if active_speed < 1.75 {
                        2.0
                    } else {
                        0.5
                    };
                    if let Some(seg) = projection.segments.iter().find(|s| {
                        app.playhead_ms >= s.output_start_ms && app.playhead_ms <= s.output_end_ms
                    }) {
                        let cid = seg.clip_id.clone();
                        app.push_undo_snapshot();
                        if let Some(c) = app
                            .project
                            .editor
                            .clip_regions
                            .iter_mut()
                            .find(|c| c.id == cid)
                        {
                            c.speed = next_speed;
                            app.set_status(format!("Set {cid} speed to {next_speed:.2}x"));
                        }
                    }
                }

                if app.project.editor.clip_regions.len() > 1
                    && ui.add(secondary_box_button("Delete Clip", palette)).clicked()
                {
                    if let Some(seg) = projection.segments.iter().find(|s| {
                        app.playhead_ms >= s.output_start_ms && app.playhead_ms <= s.output_end_ms
                    }) {
                        let cid = seg.clip_id.clone();
                        app.push_undo_snapshot();
                        app.project.editor.clip_regions.retain(|c| c.id != cid);
                        let new_total = app.projection().total_output_duration_ms.max(1000.0);
                        app.playhead_ms = app.playhead_ms.min(new_total);
                        app.set_status(format!("Deleted {cid}"));
                    }
                }

                if ui.add(secondary_box_button("Reset Clips", palette)).clicked() {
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

            ui.add_space(8.0);

            // Horizontally scrollable multi-track canvas scaled by timeline_zoom
            let label_w = 96.0_f32;
            let row_h = 27.0_f32;
            let ruler_h = 22.0_f32;
            let avail = ui.available_size();
            let canvas_h = (ruler_h + row_h * 5.0_f32 + 18.0_f32).max(avail.y - 12.0);
            let zoom_scale = app.timeline_zoom.clamp(0.5, 4.0);
            let canvas_w = ((avail.x.max(300.0) - label_w) * zoom_scale + label_w).max(avail.x);

            egui::ScrollArea::horizontal()
                .auto_shrink([false, false])
                .show(ui, |ui| {
            let (rect, response) = ui.allocate_exact_size(
                Vec2::new(canvas_w, canvas_h),
                Sense::click_and_drag(),
            );

            let track_x0 = rect.min.x + label_w;
            let track_w = (rect.width() - label_w - 6.0).max(120.0);

            let ms_to_x = |ms: f64| -> f32 {
                track_x0 + ((ms / total_ms).clamp(0.0, 1.0) as f32) * track_w
            };

            let y0 = rect.min.y + ruler_h;
            let y1 = rect.min.y + ruler_h + (row_h + 3.0);

            // Scrub playhead or select clicked zoom region
            if response.clicked() || response.dragged() {
                if let Some(pos) = response.interact_pointer_pos() {
                    if pos.x >= track_x0 {
                        let frac = ((pos.x - track_x0) / track_w).clamp(0.0, 1.0);
                        app.playhead_ms = (frac as f64) * total_ms;

                        // If clicked in Zoom track, select clicked zoom region
                        if response.clicked() && pos.y >= y1 && pos.y <= y1 + row_h {
                            if let Some(hit) = app.project.editor.zoom_regions.iter().find(|z| {
                                let rx0 = ms_to_x(z.start_ms);
                                let rx1 = ms_to_x(z.end_ms).max(rx0 + 14.0);
                                pos.x >= rx0 && pos.x <= rx1
                            }) {
                                app.selected_zoom_id = Some(hit.id.clone());
                                app.inspector_tab = InspectorTab::Zoom;
                            }
                        }
                    }
                }
            }

            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, Rounding::same(0.0), palette.canvas_bg);
            painter.rect_stroke(rect, Rounding::same(0.0), Stroke::new(1.0_f32, palette.hairline));

            // Time ruler ticks
            let tick_count = 10;
            for i in 0..=tick_count {
                let frac = i as f32 / tick_count as f32;
                let x = track_x0 + frac * track_w;
                let ms = (frac as f64) * total_ms;
                painter.line_segment(
                    [
                        Pos2::new(x, rect.min.y + ruler_h - 6.0),
                        Pos2::new(x, rect.max.y),
                    ],
                    Stroke::new(1.0_f32, palette.hairline.linear_multiply(0.55)),
                );
                painter.text(
                    Pos2::new(x + 3.0, rect.min.y + 4.0),
                    Align2::LEFT_TOP,
                    format!("{:.1}s", ms / 1000.0),
                    FontId::monospace(10.0),
                    palette.text_muted,
                );
            }

            let tracks = ["01 CLIPS", "02 ZOOM", "03 ANNOTATE", "04 AUDIO", "05 CAPTIONS"];
            for (row_idx, name) in tracks.iter().enumerate() {
                let y = rect.min.y + ruler_h + (row_idx as f32) * (row_h + 3.0);
                let row_rect =
                    Rect::from_min_size(Pos2::new(track_x0, y), Vec2::new(track_w, row_h));
                painter.rect_filled(row_rect, Rounding::same(0.0), palette.panel_bg);
                painter.rect_stroke(
                    row_rect,
                    Rounding::same(0.0),
                    Stroke::new(1.0_f32, palette.hairline),
                );
                painter.text(
                    Pos2::new(rect.min.x + 8.0, y + row_h * 0.5),
                    Align2::LEFT_CENTER,
                    *name,
                    FontId::monospace(10.0),
                    palette.text_muted,
                );
            }

            // Row 0: Projected Video Clips
            for seg in &projection.segments {
                let r = Rect::from_min_max(
                    Pos2::new(ms_to_x(seg.output_start_ms) + 1.0, y0 + 2.0),
                    Pos2::new(ms_to_x(seg.output_end_ms) - 1.0, y0 + row_h - 2.0),
                );
                painter.rect_filled(r, Rounding::same(0.0), palette.clip_track);
                painter.rect_stroke(
                    r,
                    Rounding::same(0.0),
                    Stroke::new(1.0_f32, palette.border_strong),
                );
                painter.text(
                    r.left_center() + Vec2::new(6.0, 0.0),
                    Align2::LEFT_CENTER,
                    format!("{} ({:.2}x)", seg.clip_id.to_uppercase(), seg.speed),
                    FontId::monospace(10.5),
                    Color32::WHITE,
                );
            }

            // Row 1: Zoom regions
            for z in &app.project.editor.zoom_regions {
                let r = Rect::from_min_max(
                    Pos2::new(ms_to_x(z.start_ms), y1 + 2.0),
                    Pos2::new(
                        ms_to_x(z.end_ms).max(ms_to_x(z.start_ms) + 14.0),
                        y1 + row_h - 2.0,
                    ),
                );
                let is_sel = app.selected_zoom_id.as_deref() == Some(z.id.as_str());
                painter.rect_filled(
                    r,
                    Rounding::same(0.0),
                    if is_sel {
                        palette.cta_bg
                    } else {
                        palette.zoom_track
                    },
                );
                painter.rect_stroke(
                    r,
                    Rounding::same(0.0),
                    Stroke::new(
                        1.0_f32,
                        if is_sel {
                            palette.cta_bg
                        } else {
                            palette.accent_blue_fg
                        },
                    ),
                );
                painter.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    format!("{:.1}x", z.depth.scale()),
                    FontId::monospace(10.0),
                    if is_sel {
                        palette.cta_fg
                    } else {
                        palette.accent_blue_fg
                    },
                );
            }

            // Row 2: Annotations
            let y2 = rect.min.y + ruler_h + 2.0 * (row_h + 3.0);
            for a in &app.project.editor.annotation_regions {
                let r = Rect::from_min_max(
                    Pos2::new(ms_to_x(a.start_ms), y2 + 2.0),
                    Pos2::new(
                        ms_to_x(a.end_ms).max(ms_to_x(a.start_ms) + 12.0),
                        y2 + row_h - 2.0,
                    ),
                );
                painter.rect_filled(r, Rounding::same(0.0), palette.annotation_track);
                painter.rect_stroke(
                    r,
                    Rounding::same(0.0),
                    Stroke::new(1.0_f32, palette.accent_amber_fg),
                );
            }

            // Row 3: Audio overlays
            let y3 = rect.min.y + ruler_h + 3.0 * (row_h + 3.0);
            for au in &app.project.editor.audio_regions {
                let r = Rect::from_min_max(
                    Pos2::new(ms_to_x(au.start_ms), y3 + 2.0),
                    Pos2::new(
                        ms_to_x(au.end_ms).max(ms_to_x(au.start_ms) + 12.0),
                        y3 + row_h - 2.0,
                    ),
                );
                painter.rect_filled(r, Rounding::same(0.0), palette.audio_track);
                painter.rect_stroke(
                    r,
                    Rounding::same(0.0),
                    Stroke::new(1.0_f32, palette.accent_green_fg),
                );
            }

            // Row 4: Captions
            let y4 = rect.min.y + ruler_h + 4.0 * (row_h + 3.0);
            for cap in &app.project.editor.auto_captions {
                let r = Rect::from_min_max(
                    Pos2::new(ms_to_x(cap.start_ms), y4 + 2.0),
                    Pos2::new(
                        ms_to_x(cap.end_ms).max(ms_to_x(cap.start_ms) + 12.0),
                        y4 + row_h - 2.0,
                    ),
                );
                painter.rect_filled(r, Rounding::same(0.0), palette.caption_track);
                painter.rect_stroke(
                    r,
                    Rounding::same(0.0),
                    Stroke::new(1.0_f32, palette.border_strong),
                );
            }

            // Sharp crimson vertical playhead + rectangular cap
            let px = ms_to_x(app.playhead_ms);
            painter.line_segment(
                [Pos2::new(px, rect.min.y), Pos2::new(px, rect.max.y)],
                Stroke::new(2.0_f32, palette.index_red),
            );
            let cap_rect =
                Rect::from_center_size(Pos2::new(px, rect.min.y + 6.0), Vec2::new(10.0, 10.0));
            painter.rect_filled(cap_rect, Rounding::same(0.0), palette.index_red);
                });
        });
}
