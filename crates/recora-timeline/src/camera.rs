//! Camera zoom interpolation, Recordly easing curves, connected-zoom transitions,
//! motion blur velocity estimation, and automatic zoom clustering from click events.

use crate::cursor::CursorClickEvent;
use recora_core::{ProjectEditorState, ZoomDepth, ZoomFocus, ZoomRegion, ZoomTransitionEasing};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraFrameState {
    pub scale: f32,
    pub focus_x: f32,
    pub focus_y: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub scale_velocity: f32,
    pub directional_blur_px: f32,
    pub radial_blur_strength: f32,
}

impl Default for CameraFrameState {
    fn default() -> Self {
        Self {
            scale: 1.0,
            focus_x: 0.5,
            focus_y: 0.5,
            velocity_x: 0.0,
            velocity_y: 0.0,
            scale_velocity: 0.0,
            directional_blur_px: 0.0,
            radial_blur_strength: 0.0,
        }
    }
}

/// Critically damped / tunable 2D spring used for smooth cursor and camera tracking.
#[derive(Debug, Clone, Copy)]
pub struct Spring2D {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
}

impl Spring2D {
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            vx: 0.0,
            vy: 0.0,
        }
    }

    pub fn step(
        &mut self,
        target_x: f32,
        target_y: f32,
        dt: f32,
        stiffness: f32,
        damping: f32,
        mass: f32,
    ) {
        let dt = dt.clamp(1e-4, 0.05);
        let inv_m = 1.0 / mass.max(0.05);
        let ax = (-stiffness * (self.x - target_x) - damping * self.vx) * inv_m;
        let ay = (-stiffness * (self.y - target_y) - damping * self.vy) * inv_m;
        self.vx += ax * dt;
        self.vy += ay * dt;
        self.x += self.vx * dt;
        self.y += self.vy * dt;
    }
}

/// Evaluates Recordly's five easing curves on normalized progress `t in [0, 1]`.
pub fn eval_easing(easing: ZoomTransitionEasing, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match easing {
        ZoomTransitionEasing::Linear => t,
        // Recordly signature smooth exponential ease-out-in feel
        ZoomTransitionEasing::Recordly => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
            }
        }
        ZoomTransitionEasing::Glide => 1.0 - (1.0 - t).powi(4),
        ZoomTransitionEasing::Smooth => t * t * (3.0 - 2.0 * t),
        ZoomTransitionEasing::Snappy => {
            if t == 1.0 {
                1.0
            } else {
                1.0 - 2.0_f32.powf(-10.0 * t)
            }
        }
    }
}

/// Evaluates the camera scale, focus center, and motion blur vector at timestamp `time_ms`.
pub fn evaluate_camera_at(
    state: &ProjectEditorState,
    time_ms: f64,
    cursor_xy: Option<(f32, f32)>,
) -> CameraFrameState {
    let (scale, fx, fy) = sample_raw_camera(state, time_ms, cursor_xy);
    let delta_ms = 16.6667_f64;
    let (prev_scale, prev_fx, prev_fy) =
        sample_raw_camera(state, (time_ms - delta_ms).max(0.0), cursor_xy);

    let dt_sec = (delta_ms / 1000.0) as f32;
    let vx = (fx - prev_fx) / dt_sec;
    let vy = (fy - prev_fy) / dt_sec;
    let sv = (scale - prev_scale) / dt_sec;

    let pan_speed = (vx * vx + vy * vy).sqrt();
    let zoom_speed = sv.abs();
    let tuning = &state.zoom_motion_blur_tuning;
    let blur_factor = state.zoom_motion_blur.clamp(0.0, 1.0);

    let directional_blur_px = if pan_speed > tuning.pan_velocity_threshold {
        let excess = pan_speed - tuning.pan_velocity_threshold;
        (excess * tuning.pan_response_per_second * blur_factor)
            .min(tuning.max_directional_blur_px)
    } else {
        0.0
    };

    let radial_blur_strength = if zoom_speed > tuning.zoom_velocity_threshold {
        let excess = zoom_speed - tuning.zoom_velocity_threshold;
        (excess * tuning.zoom_response_per_second * 0.04 * blur_factor)
            .min(tuning.max_radial_blur_strength)
    } else {
        0.0
    };

    CameraFrameState {
        scale,
        focus_x: fx,
        focus_y: fy,
        velocity_x: vx,
        velocity_y: vy,
        scale_velocity: sv,
        directional_blur_px,
        radial_blur_strength,
    }
}

fn sample_raw_camera(
    state: &ProjectEditorState,
    time_ms: f64,
    cursor_xy: Option<(f32, f32)>,
) -> (f32, f32, f32) {
    if state.zoom_regions.is_empty() {
        return (1.0, 0.5, 0.5);
    }

    let mut regions: Vec<&ZoomRegion> = state.zoom_regions.iter().collect();
    regions.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));

    let in_dur = state.zoom_in_duration_ms.max(80.0);
    let out_dur = state.zoom_out_duration_ms.max(80.0);
    let overlap = state.zoom_in_overlap_ms.clamp(0.0, in_dur);

    // Check connected zoom bridge between consecutive regions first
    if state.connect_zooms {
        for pair in regions.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let gap = b.start_ms - a.end_ms;
            if gap >= 0.0 && gap <= state.connected_zoom_gap_ms {
                let bridge_dur = state.connected_zoom_duration_ms.max(gap).max(120.0);
                let bridge_start = (b.start_ms - bridge_dur).max(a.start_ms);
                if time_ms >= bridge_start && time_ms <= b.start_ms {
                    let t = ((time_ms - bridge_start) / (b.start_ms - bridge_start).max(1.0)) as f32;
                    let e = eval_easing(state.connected_zoom_easing, t);
                    let sa = a.depth.scale();
                    let sb = b.depth.scale();
                    let fa = resolved_focus(a, cursor_xy);
                    let fb = resolved_focus(b, cursor_xy);
                    return (
                        lerp(sa, sb, e),
                        lerp(fa.cx, fb.cx, e),
                        lerp(fa.cy, fb.cy, e),
                    );
                }
            }
        }
    }

    // Standard single-region evaluation with zoom-in overlap & zoom-out release
    let mut best_scale = 1.0_f32;
    let mut best_fx = 0.5_f32;
    let mut best_fy = 0.5_f32;

    for r in regions {
        let enter_start = (r.start_ms - overlap).max(0.0);
        let enter_end = (enter_start + in_dur).min(r.end_ms);
        let exit_start = (r.end_ms - out_dur * 0.5).max(enter_end);
        let exit_end = r.end_ms + out_dur * 0.5;

        if time_ms < enter_start || time_ms > exit_end {
            continue;
        }

        let target_scale = r.depth.scale();
        let focus = resolved_focus(r, cursor_xy);
        let easing_in = r.easing.unwrap_or(state.zoom_in_easing);

        let weight = if time_ms < enter_end {
            let t = ((time_ms - enter_start) / (enter_end - enter_start).max(1.0)) as f32;
            eval_easing(easing_in, t)
        } else if time_ms > exit_start {
            let t = ((time_ms - exit_start) / (exit_end - exit_start).max(1.0)) as f32;
            1.0 - eval_easing(state.zoom_out_easing, t)
        } else {
            1.0
        };

        let s = lerp(1.0, target_scale, weight);
        if s > best_scale {
            best_scale = s;
            best_fx = lerp(0.5, focus.cx, weight);
            best_fy = lerp(0.5, focus.cy, weight);
        }
    }

    (best_scale, best_fx, best_fy)
}

fn resolved_focus(region: &ZoomRegion, cursor_xy: Option<(f32, f32)>) -> ZoomFocus {
    if region.follow_cursor {
        if let Some((cx, cy)) = cursor_xy {
            return ZoomFocus { cx, cy }.clamped();
        }
    }
    region.focus.clamped()
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Clusters dense mouse click activity into automatic `ZoomRegion` suggestions (Recordly Auto-Zoom).
pub fn auto_generate_zoom_regions(
    clicks: &[CursorClickEvent],
    total_duration_ms: f64,
    depth: ZoomDepth,
) -> Vec<ZoomRegion> {
    if clicks.is_empty() || total_duration_ms <= 0.0 {
        return Vec::new();
    }

    const CLUSTER_GAP_MS: f64 = 2400.0;
    const PRE_LEAD_MS: f64 = 400.0;
    const POST_HOLD_MS: f64 = 1400.0;

    let mut sorted = clicks.to_vec();
    sorted.sort_by(|a, b| a.time_ms.total_cmp(&b.time_ms));

    let mut regions = Vec::new();
    let mut cluster_start = sorted[0].time_ms;
    let mut cluster_end = sorted[0].time_ms;
    let mut sum_x = sorted[0].x as f64;
    let mut sum_y = sorted[0].y as f64;
    let mut count = 1.0_f64;

    let mut flush = |start: f64, end: f64, sx: f64, sy: f64, n: f64, idx: usize| {
        let s = (start - PRE_LEAD_MS).max(0.0);
        let e = (end + POST_HOLD_MS).min(total_duration_ms);
        if e - s >= 600.0 {
            regions.push(ZoomRegion {
                id: format!("auto-zoom-{}", idx + 1),
                start_ms: s,
                end_ms: e,
                depth,
                focus: ZoomFocus {
                    cx: (sx / n) as f32,
                    cy: (sy / n) as f32,
                }
                .clamped(),
                follow_cursor: false,
                easing: None,
            });
        }
    };

    for click in sorted.iter().skip(1) {
        if click.time_ms - cluster_end <= CLUSTER_GAP_MS {
            cluster_end = click.time_ms;
            sum_x += click.x as f64;
            sum_y += click.y as f64;
            count += 1.0;
        } else {
            let idx = regions.len();
            flush(cluster_start, cluster_end, sum_x, sum_y, count, idx);
            cluster_start = click.time_ms;
            cluster_end = click.time_ms;
            sum_x = click.x as f64;
            sum_y = click.y as f64;
            count = 1.0;
        }
    }
    let idx = regions.len();
    flush(cluster_start, cluster_end, sum_x, sum_y, count, idx);
    regions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_zooms_smoothly_and_reaches_target_scale() {
        let mut state = ProjectEditorState::default();
        state.zoom_regions.push(ZoomRegion {
            id: "z1".into(),
            start_ms: 1000.0,
            end_ms: 4000.0,
            depth: ZoomDepth::D4, // 2.2x
            focus: ZoomFocus { cx: 0.25, cy: 0.75 },
            follow_cursor: false,
            easing: None,
        });

        let before = evaluate_camera_at(&state, 100.0, None);
        assert!((before.scale - 1.0).abs() < 1e-4);

        let mid = evaluate_camera_at(&state, 2500.0, None);
        assert!((mid.scale - 2.2).abs() < 1e-3);
        assert!((mid.focus_x - 0.25).abs() < 1e-3);
        assert!((mid.focus_y - 0.75).abs() < 1e-3);
    }
}
