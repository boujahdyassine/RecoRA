//! Faithful Recordly Dark / Light / System egui visual theme tokens.

use egui::{Color32, Rounding, Stroke, Visuals};
use recora_core::ThemePreference;

#[derive(Debug, Clone, Copy)]
pub struct StudioPalette {
    pub canvas_bg: Color32,
    pub panel_bg: Color32,
    pub surface_alt: Color32,
    pub hairline: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub danger: Color32,
    pub clip_track: Color32,
    pub zoom_track: Color32,
    pub annotation_track: Color32,
    pub audio_track: Color32,
    pub caption_track: Color32,
}

impl StudioPalette {
    pub fn dark() -> Self {
        Self {
            canvas_bg: Color32::from_rgb(14, 16, 21),
            panel_bg: Color32::from_rgb(22, 25, 34),
            surface_alt: Color32::from_rgb(31, 36, 48),
            hairline: Color32::from_rgb(44, 51, 66),
            text_primary: Color32::from_rgb(243, 244, 246),
            text_muted: Color32::from_rgb(148, 163, 184),
            accent: Color32::from_rgb(37, 99, 235),
            danger: Color32::from_rgb(220, 38, 38),
            clip_track: Color32::from_rgb(51, 65, 85),
            zoom_track: Color32::from_rgb(37, 99, 235),
            annotation_track: Color32::from_rgb(217, 119, 6),
            audio_track: Color32::from_rgb(22, 163, 74),
            caption_track: Color32::from_rgb(79, 70, 229),
        }
    }

    pub fn light() -> Self {
        Self {
            canvas_bg: Color32::from_rgb(248, 250, 252),
            panel_bg: Color32::from_rgb(255, 255, 255),
            surface_alt: Color32::from_rgb(241, 245, 249),
            hairline: Color32::from_rgb(226, 232, 240),
            text_primary: Color32::from_rgb(15, 23, 42),
            text_muted: Color32::from_rgb(100, 116, 139),
            accent: Color32::from_rgb(37, 99, 235),
            danger: Color32::from_rgb(220, 38, 38),
            clip_track: Color32::from_rgb(100, 116, 139),
            zoom_track: Color32::from_rgb(37, 99, 235),
            annotation_track: Color32::from_rgb(217, 119, 6),
            audio_track: Color32::from_rgb(22, 163, 74),
            caption_track: Color32::from_rgb(79, 70, 229),
        }
    }
}

pub fn resolve_is_dark(pref: ThemePreference) -> bool {
    match pref {
        ThemePreference::Dark => true,
        ThemePreference::Light => false,
        ThemePreference::System => recora_capture::detect_windows_dark_mode(),
    }
}

pub fn apply_theme(ctx: &egui::Context, pref: ThemePreference) -> StudioPalette {
    let is_dark = resolve_is_dark(pref);
    let palette = if is_dark {
        StudioPalette::dark()
    } else {
        StudioPalette::light()
    };

    let mut visuals = if is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = palette.panel_bg;
    visuals.window_fill = palette.panel_bg;
    visuals.extreme_bg_color = palette.canvas_bg;
    visuals.faint_bg_color = palette.surface_alt;
    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.hairline);
    visuals.widgets.inactive.bg_fill = palette.surface_alt;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.hairline);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.accent);
    visuals.window_rounding = Rounding::same(10.0);

    ctx.set_visuals(visuals);
    palette
}
