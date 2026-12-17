//! Cursor telemetry recording format, spring-smoothed playback trajectory,
//! velocity-driven sway, click bounce, per-button click ripples, and idle auto-hide.

use crate::camera::Spring2D;
use recora_core::{
    CursorClickEffectButton, CursorClickEffectOverride, CursorClickEffectStyle,
    CursorVisualType, ProjectEditorState,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MouseButton {
    Left = 1,
    Right = 2,
    Middle = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorTelemetrySample {
    pub time_ms: f64,
    /// Normalized [0..1] X coordinate within the captured source frame.
    pub x: f32,
    /// Normalized [0..1] Y coordinate within the captured source frame.
    pub y: f32,
    #[serde(default)]
    pub shape: CursorVisualType,
    #[serde(default = "default_true")]
    pub visible: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorClickEvent {
    pub time_ms: f64,
    pub x: f32,
    pub y: f32,
    pub button: MouseButton,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorTelemetry {
    pub samples: Vec<CursorTelemetrySample>,
    pub clicks: Vec<CursorClickEvent>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveClickRipple {
    pub x: f32,
    pub y: f32,
    pub progress: f32,
    pub style: CursorClickEffectStyle,
    pub color: String,
    pub scale: f32,
    pub opacity: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CursorPose {
    pub x: f32,
    pub y: f32,
    pub shape: CursorVisualType,
    pub scale: f32,
    pub rotation_rad: f32,
    pub opacity: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub ripples: Vec<ActiveClickRipple>,
}

impl CursorTelemetry {
    pub fn load_from_path(path: &Path) -> std::io::Result<Self> {
        let raw = fs::read_to_string(path)?;
        serde_json::from_str(&raw)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }

    pub fn save_to_path(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_string(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }

    /// Raw linear interpolation of cursor sample at `time_ms`.
    pub fn sample_raw(&self, time_ms: f64) -> Option<CursorTelemetrySample> {
        if self.samples.is_empty() {
            return None;
        }
        let idx = self.samples.partition_point(|s| s.time_ms <= time_ms);
        if idx == 0 {
            return Some(self.samples[0]);
        }
        if idx >= self.samples.len() {
            return self.samples.last().copied();
        }
        let prev = self.samples[idx - 1];
        let next = self.samples[idx];
        let span = (next.time_ms - prev.time_ms).max(1e-3);
        let t = ((time_ms - prev.time_ms) / span).clamp(0.0, 1.0) as f32;
        Some(CursorTelemetrySample {
            time_ms,
            x: prev.x + (next.x - prev.x) * t,
            y: prev.y + (next.y - prev.y) * t,
            shape: prev.shape,
            visible: prev.visible,
        })
    }

    /// Evaluates smoothed cursor pose (spring smoothing, sway, click bounce, idle auto-hide,
    /// and per-button click ripples) at `time_ms`.
    pub fn evaluate_pose(&self, state: &ProjectEditorState, time_ms: f64) -> Option<CursorPose> {
        if !state.show_cursor || self.samples.is_empty() {
            return None;
        }

        // Integrate a short local window (up to 600ms back) with fixed 120Hz substeps for deterministic seeking.
        let window_start = (time_ms - 600.0).max(self.samples[0].time_ms);
        let initial = self.sample_raw(window_start)?;
        let mut spring = Spring2D::new(initial.x, initial.y);

        let smoothing = state.cursor_smoothing.clamp(0.0, 1.0);
        let base_stiffness = 420.0 * (1.0 - smoothing * 0.72);
        let stiffness = (base_stiffness * state.cursor_spring_stiffness_multiplier).max(20.0);
        let damping = (2.0 * stiffness.sqrt() * 0.92 * state.cursor_spring_damping_multiplier).max(5.0);
        let mass = state.cursor_spring_mass_multiplier.max(0.2);

        let step_ms = 1000.0 / 120.0;
        let mut t = window_start;
        while t < time_ms {
            let next_t = (t + step_ms).min(time_ms);
            let dt = ((next_t - t) / 1000.0) as f32;
            if let Some(target) = self.sample_raw(next_t) {
                if smoothing <= 0.01 {
                    spring.vx = (target.x - spring.x) / dt.max(1e-4);
                    spring.vy = (target.y - spring.y) / dt.max(1e-4);
                    spring.x = target.x;
                    spring.y = target.y;
                } else {
                    spring.step(target.x, target.y, dt, stiffness, damping, mass);
                }
            }
            t = next_t;
        }

        let current_raw = self.sample_raw(time_ms)?;
        let shape = if state.always_use_pointer_cursor {
            CursorVisualType::Arrow
        } else {
            current_raw.shape
        };

        // Velocity-driven sway tilt
        let sway_rad = (spring.vx * 0.25 * state.cursor_sway).clamp(-0.35, 0.35);

        // Idle auto-hide opacity calculation
        let mut opacity = if current_raw.visible { 1.0_f32 } else { 0.0_f32 };
        if state.cursor_idle_hide.enabled && opacity > 0.0 {
            let idle_ms = self.idle_duration_before(time_ms);
            if idle_ms > state.cursor_idle_hide.delay_ms {
                let over = idle_ms - state.cursor_idle_hide.delay_ms;
                let fade = state.cursor_idle_hide.fade_duration_ms.max(1.0);
                opacity *= (1.0 - (over / fade) as f32).clamp(0.0, 1.0);
            }
        }

        // Click bounce + active click ripples (respecting per-button overrides)
        let mut bounce_scale = 1.0_f32;
        let mut ripples = Vec::new();
        for click in &self.clicks {
            let elapsed = time_ms - click.time_ms;
            if elapsed < 0.0 {
                continue;
            }
            let resolved = resolve_click_effect(state, click.button);
            let bounce_dur = resolved.bounce_duration_ms.max(1.0) as f64;
            if elapsed <= bounce_dur && resolved.bounce > 0.0 {
                let p = (elapsed / bounce_dur) as f32;
                let dip = (p * std::f32::consts::PI).sin() * (0.09 * resolved.bounce);
                bounce_scale = bounce_scale.min((1.0 - dip).clamp(0.55, 1.0));
            }

            let ripple_dur = resolved.duration_ms.max(60.0) as f64;
            if elapsed <= ripple_dur && resolved.effect != CursorClickEffectStyle::None {
                ripples.push(ActiveClickRipple {
                    x: click.x,
                    y: click.y,
                    progress: (elapsed / ripple_dur) as f32,
                    style: resolved.effect,
                    color: resolved.color,
                    scale: resolved.scale,
                    opacity: resolved.opacity,
                });
            }
        }

        Some(CursorPose {
            x: spring.x,
            y: spring.y,
            shape,
            scale: state.cursor_size * bounce_scale,
            rotation_rad: sway_rad,
            opacity,
            velocity_x: spring.vx,
            velocity_y: spring.vy,
            ripples,
        })
    }

    fn idle_duration_before(&self, time_ms: f64) -> f64 {
        let Some(curr) = self.sample_raw(time_ms) else {
            return 0.0;
        };
        let mut last_move = self.samples.first().map(|s| s.time_ms).unwrap_or(time_ms);
        for s in self.samples.iter().rev() {
            if s.time_ms > time_ms {
                continue;
            }
            let dx = (s.x - curr.x).abs();
            let dy = (s.y - curr.y).abs();
            if dx > 0.002 || dy > 0.002 {
                last_move = s.time_ms;
                break;
            }
        }
        (time_ms - last_move).max(0.0)
    }
}

pub fn resolve_click_effect(
    state: &ProjectEditorState,
    button: MouseButton,
) -> CursorClickEffectOverride {
    let shared = CursorClickEffectOverride {
        effect: state.cursor_click_effect,
        color: state.cursor_click_effect_color.clone(),
        scale: state.cursor_click_effect_scale,
        opacity: state.cursor_click_effect_opacity,
        duration_ms: state.cursor_click_effect_duration_ms,
        bounce: state.cursor_click_bounce,
        bounce_duration_ms: state.cursor_click_bounce_duration,
    };

    if !state.cursor_per_button_click_effects.enabled {
        return shared;
    }

    let key = match button {
        MouseButton::Right => Some(CursorClickEffectButton::Right),
        MouseButton::Middle => Some(CursorClickEffectButton::Middle),
        MouseButton::Left => None,
    };

    key.and_then(|k| state.cursor_per_button_click_effects.buttons.get(&k).cloned())
        .unwrap_or(shared)
}

fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_smoothed_cursor_with_click_bounce_and_ripple() {
        let telemetry = CursorTelemetry {
            samples: vec![
                CursorTelemetrySample {
                    time_ms: 0.0,
                    x: 0.1,
                    y: 0.1,
                    shape: CursorVisualType::Arrow,
                    visible: true,
                },
                CursorTelemetrySample {
                    time_ms: 500.0,
                    x: 0.6,
                    y: 0.4,
                    shape: CursorVisualType::Pointer,
                    visible: true,
                },
            ],
            clicks: vec![CursorClickEvent {
                time_ms: 400.0,
                x: 0.5,
                y: 0.34,
                button: MouseButton::Left,
            }],
        };

        let state = ProjectEditorState::default();
        let pose = telemetry
            .evaluate_pose(&state, 460.0)
            .expect("cursor pose should exist");
        assert!(pose.x > 0.1 && pose.x <= 0.65);
        assert!(pose.scale < state.cursor_size);
        assert_eq!(pose.ripples.len(), 1);
    }
}
