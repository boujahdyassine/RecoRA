//! Sharp architectural boxed visual theme tokens (ArtCraft-inspired dark & light modes)
//! with stark inverted primary CTAs, 1px hairline grids, 0px corners, and red index markers.

use egui::{Color32, Margin, RichText, Rounding, Stroke, Vec2, Visuals};
use recora_core::ThemePreference;

#[derive(Debug, Clone, Copy)]
pub struct StudioPalette {
    pub is_dark: bool,
    pub canvas_bg: Color32,
    pub panel_bg: Color32,
    pub surface_alt: Color32,
    pub hairline: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub cta_bg: Color32,
    pub cta_fg: Color32,
    pub index_red: Color32,
    pub danger: Color32,
    pub accent_blue_bg: Color32,
    pub accent_blue_fg: Color32,
    pub accent_amber_bg: Color32,
    pub accent_amber_fg: Color32,
    pub accent_green_bg: Color32,
    pub accent_green_fg: Color32,
    pub clip_track: Color32,
    pub zoom_track: Color32,
    pub annotation_track: Color32,
    pub audio_track: Color32,
    pub caption_track: Color32,
}

impl StudioPalette {
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            canvas_bg: Color32::from_rgb(9, 9, 11),
            panel_bg: Color32::from_rgb(17, 17, 19),
            surface_alt: Color32::from_rgb(24, 24, 27),
            hairline: Color32::from_rgb(38, 38, 44),
            border_strong: Color32::from_rgb(68, 68, 78),
            text_primary: Color32::from_rgb(244, 244, 245),
            text_muted: Color32::from_rgb(142, 142, 152),
            cta_bg: Color32::from_rgb(255, 255, 255),
            cta_fg: Color32::from_rgb(9, 9, 11),
            index_red: Color32::from_rgb(239, 68, 68),
            danger: Color32::from_rgb(220, 38, 38),
            accent_blue_bg: Color32::from_rgb(15, 29, 50),
            accent_blue_fg: Color32::from_rgb(96, 165, 250),
            accent_amber_bg: Color32::from_rgb(38, 29, 11),
            accent_amber_fg: Color32::from_rgb(245, 158, 11),
            accent_green_bg: Color32::from_rgb(10, 36, 23),
            accent_green_fg: Color32::from_rgb(52, 211, 153),
            clip_track: Color32::from_rgb(39, 39, 46),
            zoom_track: Color32::from_rgb(30, 58, 95),
            annotation_track: Color32::from_rgb(120, 72, 14),
            audio_track: Color32::from_rgb(16, 82, 54),
            caption_track: Color32::from_rgb(64, 48, 108),
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            canvas_bg: Color32::from_rgb(244, 244, 245),
            panel_bg: Color32::from_rgb(255, 255, 255),
            surface_alt: Color32::from_rgb(236, 236, 240),
            hairline: Color32::from_rgb(212, 212, 218),
            border_strong: Color32::from_rgb(161, 161, 170),
            text_primary: Color32::from_rgb(9, 9, 11),
            text_muted: Color32::from_rgb(100, 100, 112),
            cta_bg: Color32::from_rgb(9, 9, 11),
            cta_fg: Color32::from_rgb(255, 255, 255),
            index_red: Color32::from_rgb(220, 38, 38),
            danger: Color32::from_rgb(220, 38, 38),
            accent_blue_bg: Color32::from_rgb(219, 234, 254),
            accent_blue_fg: Color32::from_rgb(29, 78, 216),
            accent_amber_bg: Color32::from_rgb(254, 243, 199),
            accent_amber_fg: Color32::from_rgb(180, 83, 9),
            accent_green_bg: Color32::from_rgb(209, 250, 229),
            accent_green_fg: Color32::from_rgb(4, 120, 87),
            clip_track: Color32::from_rgb(82, 82, 91),
            zoom_track: Color32::from_rgb(37, 99, 235),
            annotation_track: Color32::from_rgb(217, 119, 6),
            audio_track: Color32::from_rgb(5, 150, 105),
            caption_track: Color32::from_rgb(109, 40, 217),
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
    visuals.window_stroke = Stroke::new(1.0_f32, palette.border_strong);
    visuals.window_rounding = Rounding::same(0.0);
    visuals.menu_rounding = Rounding::same(0.0);

    visuals.selection.bg_fill = palette.cta_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.cta_fg);

    visuals.widgets.noninteractive.bg_fill = palette.panel_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.hairline);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text_primary);
    visuals.widgets.noninteractive.rounding = Rounding::same(0.0);

    visuals.widgets.inactive.bg_fill = palette.surface_alt;
    visuals.widgets.inactive.weak_bg_fill = palette.surface_alt;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.hairline);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text_primary);
    visuals.widgets.inactive.rounding = Rounding::same(0.0);

    visuals.widgets.hovered.bg_fill = if is_dark {
        Color32::from_rgb(34, 34, 40)
    } else {
        Color32::from_rgb(226, 226, 232)
    };
    visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.text_primary);
    visuals.widgets.hovered.rounding = Rounding::same(0.0);

    visuals.widgets.active.bg_fill = palette.cta_bg;
    visuals.widgets.active.weak_bg_fill = palette.cta_bg;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, palette.cta_bg);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, palette.cta_fg);
    visuals.widgets.active.rounding = Rounding::same(0.0);

    visuals.widgets.open.bg_fill = palette.surface_alt;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, palette.border_strong);
    visuals.widgets.open.rounding = Rounding::same(0.0);

    ctx.set_visuals(visuals);
    palette
}

/// Stark high-contrast inverted primary CTA box (pure white with black uppercase text in dark mode).
pub fn primary_cta_button(label: &str, palette: StudioPalette) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(label.to_uppercase())
            .strong()
            .monospace()
            .size(11.5)
            .color(palette.cta_fg),
    )
    .fill(palette.cta_bg)
    .stroke(Stroke::new(1.0_f32, palette.cta_bg))
    .rounding(Rounding::same(0.0))
    .min_size(Vec2::new(0.0, 28.0))
}

/// Outlined architectural toggle/nav box button (inverted when active, sharp bordered box otherwise).
pub fn boxed_tab_button(label: &str, active: bool, palette: StudioPalette) -> egui::Button<'static> {
    let (bg, fg, border) = if active {
        (palette.cta_bg, palette.cta_fg, palette.cta_bg)
    } else {
        (palette.panel_bg, palette.text_muted, palette.hairline)
    };
    egui::Button::new(
        RichText::new(label.to_uppercase())
            .strong()
            .monospace()
            .size(11.0)
            .color(fg),
    )
    .fill(bg)
    .stroke(Stroke::new(1.0_f32, border))
    .rounding(Rounding::same(0.0))
    .min_size(Vec2::new(0.0, 26.0))
}

/// Flat outlined secondary action button.
pub fn secondary_box_button(label: &str, palette: StudioPalette) -> egui::Button<'static> {
    egui::Button::new(
        RichText::new(label.to_uppercase())
            .monospace()
            .size(11.0)
            .color(palette.text_primary),
    )
    .fill(palette.panel_bg)
    .stroke(Stroke::new(1.0_f32, palette.hairline))
    .rounding(Rounding::same(0.0))
    .min_size(Vec2::new(0.0, 26.0))
}

/// Signature ArtCraft boxed container frame with 1px hairline border and 0px rounding.
pub fn boxed_frame(palette: StudioPalette) -> egui::Frame {
    egui::Frame::none()
        .fill(palette.panel_bg)
        .stroke(Stroke::new(1.0_f32, palette.hairline))
        .rounding(Rounding::same(0.0))
        .inner_margin(Margin::same(12.0))
}

/// Draws a numbered section heading with the ArtCraft crimson index (`01`) + uppercase title.
pub fn section_heading(ui: &mut egui::Ui, index: &str, title: &str, palette: StudioPalette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(
            RichText::new(index)
                .monospace()
                .strong()
                .size(11.0)
                .color(palette.index_red),
        );
        ui.label(
            RichText::new(title.to_uppercase())
                .strong()
                .size(12.0)
                .color(palette.text_primary),
        );
    });
    ui.add_space(6.0);
}

/// Draws a crisp rectangular technical status badge (non-pill, 0px corners).
pub fn status_badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::none()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, fg.linear_multiply(0.45)))
        .rounding(Rounding::same(0.0))
        .inner_margin(Margin::symmetric(6.0, 2.0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text.to_uppercase())
                    .monospace()
                    .strong()
                    .size(10.0)
                    .color(fg),
            );
        });
}
