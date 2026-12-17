//! Recordly-compatible `.recordly` project schema, serialization, migration, and atomic persistence.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const CURRENT_PROJECT_VERSION: u32 = 2;

pub const DEFAULT_CURSOR_SIZE: f32 = 3.0;
pub const DEFAULT_CURSOR_SMOOTHING: f32 = 0.67;
pub const DEFAULT_CURSOR_MOTION_BLUR: f32 = 0.6;
pub const DEFAULT_CURSOR_CLICK_BOUNCE: f32 = 2.5;
pub const DEFAULT_CURSOR_CLICK_BOUNCE_DURATION_MS: f32 = 230.0;
pub const DEFAULT_CURSOR_SWAY: f32 = 0.4;
pub const DEFAULT_CURSOR_ZOOM_SCALING: f32 = 0.0;
pub const DEFAULT_ZOOM_SMOOTHNESS: f32 = 0.5;
pub const DEFAULT_ZOOM_MOTION_BLUR: f32 = 0.35;
pub const DEFAULT_ZOOM_IN_DURATION_MS: f64 = 1522.575;
pub const DEFAULT_ZOOM_IN_OVERLAP_MS: f64 = 500.0;
pub const DEFAULT_ZOOM_OUT_DURATION_MS: f64 = 1015.05;
pub const DEFAULT_CONNECTED_ZOOM_GAP_MS: f64 = 500.0;
pub const DEFAULT_CONNECTED_ZOOM_DURATION_MS: f64 = 1000.0;
pub const DEFAULT_SHADOW_INTENSITY: f32 = 0.5;
pub const DEFAULT_WEBCAM_SIZE: f32 = 50.0;
pub const DEFAULT_WEBCAM_ROUNDNESS: f32 = 20.0;
pub const DEFAULT_WEBCAM_SHADOW: f32 = 0.2;
pub const DEFAULT_WEBCAM_MARGIN: f32 = 24.0;

#[derive(Debug, Error)]
pub enum ProjectError {
    #[error("I/O error accessing project file '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("Failed to parse .recordly project JSON: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("Project has unsupported version {0}")]
    UnsupportedVersion(u32),
    #[error("Project is missing a valid videoPath")]
    MissingVideoPath,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CursorVisualType {
    Arrow,
    Text,
    Pointer,
    Crosshair,
    OpenHand,
    ClosedHand,
    ResizeEw,
    ResizeNs,
    NotAllowed,
    Move,
    ResizeNwse,
    ResizeNesw,
}

impl Default for CursorVisualType {
    fn default() -> Self {
        Self::Arrow
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CursorStyle {
    Tahoe,
    Macos,
    Windows,
    Circle,
    Classic,
    #[serde(other)]
    Custom,
}

impl Default for CursorStyle {
    fn default() -> Self {
        Self::Tahoe
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CursorClickEffectStyle {
    None,
    Ring,
    Pulse,
    Ripple,
    Spotlight,
}

impl Default for CursorClickEffectStyle {
    fn default() -> Self {
        Self::Ring
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CursorClickEffectButton {
    Right,
    Middle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorClickEffectOverride {
    #[serde(default)]
    pub effect: CursorClickEffectStyle,
    #[serde(default = "default_click_effect_color")]
    pub color: String,
    #[serde(default = "default_one_f32")]
    pub scale: f32,
    #[serde(default = "default_click_opacity")]
    pub opacity: f32,
    #[serde(default = "default_click_duration_ms")]
    pub duration_ms: f32,
    #[serde(default = "default_click_bounce")]
    pub bounce: f32,
    #[serde(default = "default_click_bounce_duration")]
    pub bounce_duration_ms: f32,
}

impl Default for CursorClickEffectOverride {
    fn default() -> Self {
        Self {
            effect: CursorClickEffectStyle::Ring,
            color: default_click_effect_color(),
            scale: 1.0,
            opacity: 0.75,
            duration_ms: 420.0,
            bounce: DEFAULT_CURSOR_CLICK_BOUNCE,
            bounce_duration_ms: DEFAULT_CURSOR_CLICK_BOUNCE_DURATION_MS,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorPerButtonClickEffects {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub buttons: HashMap<CursorClickEffectButton, CursorClickEffectOverride>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_with_advanced: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorIdleHideSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_idle_delay_ms")]
    pub delay_ms: f64,
    #[serde(default = "default_idle_fade_ms")]
    pub fade_duration_ms: f64,
}

impl Default for CursorIdleHideSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            delay_ms: 2500.0,
            fade_duration_ms: 300.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ZoomTransitionEasing {
    Recordly,
    Glide,
    Smooth,
    Snappy,
    Linear,
}

impl Default for ZoomTransitionEasing {
    fn default() -> Self {
        Self::Recordly
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
pub enum ZoomDepth {
    D1 = 1,
    D2 = 2,
    D3 = 3,
    D4 = 4,
    D5 = 5,
    D6 = 6,
}

impl Default for ZoomDepth {
    fn default() -> Self {
        Self::D3
    }
}

impl ZoomDepth {
    pub fn scale(self) -> f32 {
        match self {
            Self::D1 => 1.25,
            Self::D2 => 1.5,
            Self::D3 => 1.8,
            Self::D4 => 2.2,
            Self::D5 => 3.5,
            Self::D6 => 5.0,
        }
    }
}

impl From<u8> for ZoomDepth {
    fn from(v: u8) -> Self {
        match v {
            1 => Self::D1,
            2 => Self::D2,
            3 => Self::D3,
            4 => Self::D4,
            5 => Self::D5,
            _ => Self::D6,
        }
    }
}

impl From<ZoomDepth> for u8 {
    fn from(d: ZoomDepth) -> Self {
        d as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ZoomFocus {
    pub cx: f32,
    pub cy: f32,
}

impl Default for ZoomFocus {
    fn default() -> Self {
        Self { cx: 0.5, cy: 0.5 }
    }
}

impl ZoomFocus {
    pub fn clamped(self) -> Self {
        Self {
            cx: self.cx.clamp(0.0, 1.0),
            cy: self.cy.clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoomRegion {
    pub id: String,
    pub start_ms: f64,
    pub end_ms: f64,
    #[serde(default)]
    pub depth: ZoomDepth,
    #[serde(default)]
    pub focus: ZoomFocus,
    #[serde(default)]
    pub follow_cursor: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easing: Option<ZoomTransitionEasing>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoomMotionBlurTuning {
    #[serde(default)]
    pub pan_velocity_threshold: f32,
    #[serde(default)]
    pub zoom_velocity_threshold: f32,
    #[serde(default = "default_max_dir_blur")]
    pub max_directional_blur_px: f32,
    #[serde(default = "default_one_f32")]
    pub max_radial_blur_strength: f32,
    #[serde(default = "default_pan_response")]
    pub pan_response_per_second: f32,
    #[serde(default = "default_zoom_response")]
    pub zoom_response_per_second: f32,
    #[serde(default = "default_zoom_safe_zone")]
    pub zoom_safe_zone_radius_px: f32,
}

impl Default for ZoomMotionBlurTuning {
    fn default() -> Self {
        Self {
            pan_velocity_threshold: 0.0,
            zoom_velocity_threshold: 0.0,
            max_directional_blur_px: 41.8,
            max_radial_blur_strength: 1.0,
            pan_response_per_second: 11.0,
            zoom_response_per_second: 9.0,
            zoom_safe_zone_radius_px: 6.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrimRegion {
    pub id: String,
    pub start_ms: f64,
    pub end_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipRegion {
    pub id: String,
    pub start_ms: f64,
    pub end_ms: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_start_ms: Option<f64>,
    #[serde(default = "default_one_f64")]
    pub speed: f64,
}

impl ClipRegion {
    pub fn source_start(&self) -> f64 {
        self.source_start_ms.unwrap_or(self.start_ms)
    }

    pub fn source_duration(&self) -> f64 {
        (self.end_ms - self.start_ms).max(0.0)
    }

    pub fn source_end(&self) -> f64 {
        self.source_start() + self.source_duration()
    }

    pub fn effective_speed(&self) -> f64 {
        if self.speed.is_finite() && self.speed > 0.05 {
            self.speed
        } else {
            1.0
        }
    }

    pub fn output_duration_ms(&self) -> f64 {
        self.source_duration() / self.effective_speed()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedRegion {
    pub id: String,
    pub start_ms: f64,
    pub end_ms: f64,
    pub speed: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnnotationType {
    Text,
    Image,
    Figure,
    Blur,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlurMode {
    Blur,
    Pixelate,
}

impl Default for BlurMode {
    fn default() -> Self {
        Self::Blur
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArrowDirection {
    Up,
    Down,
    Left,
    Right,
    UpRight,
    UpLeft,
    DownRight,
    DownLeft,
}

impl Default for ArrowDirection {
    fn default() -> Self {
        Self::Right
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FigureData {
    #[serde(default)]
    pub arrow_direction: ArrowDirection,
    #[serde(default = "default_figure_color")]
    pub color: String,
    #[serde(default = "default_stroke_width")]
    pub stroke_width: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AnnotationPosition {
    pub x: f32,
    pub y: f32,
}

impl Default for AnnotationPosition {
    fn default() -> Self {
        Self { x: 50.0, y: 50.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AnnotationSize {
    pub width: f32,
    pub height: f32,
}

impl Default for AnnotationSize {
    fn default() -> Self {
        Self {
            width: 30.0,
            height: 20.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationTextStyle {
    #[serde(default = "default_black")]
    pub color: String,
    #[serde(default = "default_transparent")]
    pub background_color: String,
    #[serde(default = "default_annotation_font_size")]
    pub font_size: f32,
    #[serde(default = "default_font_family")]
    pub font_family: String,
    #[serde(default = "default_bold")]
    pub font_weight: String,
    #[serde(default = "default_normal")]
    pub font_style: String,
    #[serde(default = "default_none_str")]
    pub text_decoration: String,
    #[serde(default = "default_center")]
    pub text_align: String,
    #[serde(default = "default_border_radius_8")]
    pub border_radius: f32,
}

impl Default for AnnotationTextStyle {
    fn default() -> Self {
        Self {
            color: default_black(),
            background_color: default_transparent(),
            font_size: 32.0,
            font_family: default_font_family(),
            font_weight: default_bold(),
            font_style: default_normal(),
            text_decoration: default_none_str(),
            text_align: default_center(),
            border_radius: 8.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationRegion {
    pub id: String,
    pub start_ms: f64,
    pub end_ms: f64,
    pub r#type: AnnotationType,
    #[serde(default)]
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_content: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_content: Option<String>,
    #[serde(default)]
    pub position: AnnotationPosition,
    #[serde(default)]
    pub size: AnnotationSize,
    #[serde(default)]
    pub style: AnnotationTextStyle,
    #[serde(default)]
    pub z_index: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figure_data: Option<FigureData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur_intensity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur_mode: Option<BlurMode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioRegion {
    pub id: String,
    pub start_ms: f64,
    pub end_ms: f64,
    pub audio_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_start_ms: Option<f64>,
    #[serde(default = "default_one_f32")]
    pub volume: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normalize: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_index: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceAudioTrackSetting {
    #[serde(default = "default_one_f32")]
    pub volume: f32,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub normalize: bool,
}

impl Default for SourceAudioTrackSetting {
    fn default() -> Self {
        Self {
            volume: 1.0,
            muted: false,
            normalize: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceAudioTrackSettings {
    #[serde(default)]
    pub system: SourceAudioTrackSetting,
    #[serde(default)]
    pub microphone: SourceAudioTrackSetting,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionCueWord {
    pub text: String,
    pub start_ms: f64,
    pub end_ms: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leading_space: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionCue {
    pub id: String,
    pub start_ms: f64,
    pub end_ms: f64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<Vec<CaptionCueWord>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoCaptionAnimation {
    None,
    Fade,
    Rise,
    Pop,
}

impl Default for AutoCaptionAnimation {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AutoCaptionStyle {
    Classic,
    Tiktok,
    Karaoke,
    Minimal,
    Neon,
    Paper,
    Reveal,
    Serif,
    Hormozi,
    Beast,
    Hustle,
    Box,
    SoftAi,
    Poppin,
    AliAbdaal,
    ImanLuxury,
    CrimsonPop,
    YellowBox,
    KaraokeBlue,
    NeonTube,
    Cyber,
    Podcast,
    Vox,
    Sunset,
    Aurora,
    Arcade,
    Doodle,
    Shorts,
    HormoziBox,
    AliPill,
    KaraokeBox,
    Typewriter,
    Wave,
    SlideIn,
    Dreamy,
    Stamp,
    Retro3d,
    Handwritten,
    LowerThird,
    Headline,
    Shake,
    ClassicBox,
    Cinema,
    Flip,
    Drop,
    BeatSync,
    Punch,
    #[serde(other)]
    Custom,
}

impl Default for AutoCaptionStyle {
    fn default() -> Self {
        Self::Reveal
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoCaptionSettings {
    #[serde(default)]
    pub style: Option<AutoCaptionStyle>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub timeline_quick_add: bool,
    #[serde(default = "default_auto_lang")]
    pub language: String,
    #[serde(default = "default_font_family")]
    pub font_family: String,
    #[serde(default = "default_caption_font_size")]
    pub font_size: f32,
    #[serde(default = "default_caption_bottom_offset")]
    pub bottom_offset: f32,
    #[serde(default = "default_fifty")]
    pub horizontal_position: f32,
    #[serde(default = "default_caption_max_width")]
    pub max_width: f32,
    #[serde(default = "default_one_u32")]
    pub max_rows: u32,
    #[serde(default)]
    pub animation_style: AutoCaptionAnimation,
    #[serde(default = "default_border_radius_8")]
    pub box_radius: f32,
    #[serde(default = "default_white")]
    pub text_color: String,
    #[serde(default = "default_white")]
    pub inactive_text_color: String,
    #[serde(default = "default_one_f32")]
    pub background_opacity: f32,
}

impl Default for AutoCaptionSettings {
    fn default() -> Self {
        Self {
            style: Some(AutoCaptionStyle::Reveal),
            enabled: false,
            timeline_quick_add: true,
            language: default_auto_lang(),
            font_family: default_font_family(),
            font_size: 30.0,
            bottom_offset: 3.0,
            horizontal_position: 50.0,
            max_width: 62.0,
            max_rows: 1,
            animation_style: AutoCaptionAnimation::None,
            box_radius: 8.0,
            text_color: default_white(),
            inactive_text_color: default_white(),
            background_opacity: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WebcamShape {
    Circle,
    Squircle,
    Rectangle,
}

impl Default for WebcamShape {
    fn default() -> Self {
        Self::Circle
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WebcamPreviewFrame {
    Standard,
    SoftBlur,
}

impl Default for WebcamPreviewFrame {
    fn default() -> Self {
        Self::SoftBlur
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WebcamCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Default for WebcamCorner {
    fn default() -> Self {
        Self::BottomRight
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WebcamPositionPreset {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    TopCenter,
    CenterLeft,
    Center,
    CenterRight,
    BottomCenter,
    Custom,
}

impl Default for WebcamPositionPreset {
    fn default() -> Self {
        Self::BottomRight
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CropRegion {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Default for CropRegion {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Padding {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked: Option<bool>,
}

impl Default for Padding {
    fn default() -> Self {
        Self {
            top: 0.0,
            bottom: 0.0,
            left: 0.0,
            right: 0.0,
            linked: Some(true),
        }
    }
}

impl Padding {
    pub fn window_default() -> Self {
        Self {
            top: 25.0,
            bottom: 25.0,
            left: 25.0,
            right: 25.0,
            linked: Some(true),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptureSourceKind {
    Screen,
    Window,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebcamOverlaySettings {
    #[serde(default)]
    pub shape: Option<WebcamShape>,
    #[serde(default)]
    pub preview_frame: Option<WebcamPreviewFrame>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub source_path: Option<String>,
    #[serde(default)]
    pub time_offset_ms: f64,
    #[serde(default = "default_true")]
    pub mirror: bool,
    #[serde(default)]
    pub crop_region: CropRegion,
    #[serde(default)]
    pub corner: WebcamCorner,
    #[serde(default)]
    pub position_preset: WebcamPositionPreset,
    #[serde(default = "default_one_f32")]
    pub position_x: f32,
    #[serde(default = "default_one_f32")]
    pub position_y: f32,
    #[serde(default = "default_webcam_size")]
    pub size: f32,
    #[serde(default = "default_webcam_size")]
    pub width: f32,
    #[serde(default = "default_webcam_size")]
    pub height: f32,
    #[serde(default = "default_true")]
    pub react_to_zoom: bool,
    #[serde(default = "default_webcam_roundness")]
    pub roundness: f32,
    #[serde(default = "default_webcam_shadow")]
    pub shadow: f32,
    #[serde(default = "default_webcam_margin")]
    pub margin: f32,
}

impl Default for WebcamOverlaySettings {
    fn default() -> Self {
        Self {
            shape: Some(WebcamShape::Circle),
            preview_frame: Some(WebcamPreviewFrame::SoftBlur),
            enabled: false,
            source_path: None,
            time_offset_ms: 0.0,
            mirror: true,
            crop_region: CropRegion::default(),
            corner: WebcamCorner::BottomRight,
            position_preset: WebcamPositionPreset::BottomRight,
            position_x: 1.0,
            position_y: 1.0,
            size: DEFAULT_WEBCAM_SIZE,
            width: DEFAULT_WEBCAM_SIZE,
            height: DEFAULT_WEBCAM_SIZE,
            react_to_zoom: true,
            roundness: DEFAULT_WEBCAM_ROUNDNESS,
            shadow: DEFAULT_WEBCAM_SHADOW,
            margin: DEFAULT_WEBCAM_MARGIN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AspectRatio {
    #[serde(rename = "16:9")]
    Ratio16x9,
    #[serde(rename = "9:16")]
    Ratio9x16,
    #[serde(rename = "1:1")]
    Ratio1x1,
    #[serde(rename = "4:3")]
    Ratio4x3,
    #[serde(rename = "4:5")]
    Ratio4x5,
    #[serde(rename = "21:9")]
    Ratio21x9,
    #[serde(rename = "auto")]
    Auto,
}

impl Default for AspectRatio {
    fn default() -> Self {
        Self::Ratio16x9
    }
}

impl AspectRatio {
    pub fn ratio(self, source_w: u32, source_h: u32) -> f32 {
        match self {
            Self::Ratio16x9 => 16.0 / 9.0,
            Self::Ratio9x16 => 9.0 / 16.0,
            Self::Ratio1x1 => 1.0,
            Self::Ratio4x3 => 4.0 / 3.0,
            Self::Ratio4x5 => 4.0 / 5.0,
            Self::Ratio21x9 => 21.0 / 9.0,
            Self::Auto => {
                if source_h == 0 {
                    16.0 / 9.0
                } else {
                    source_w as f32 / source_h as f32
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WallpaperPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub color_a: [u8; 3],
    pub color_b: [u8; 3],
    pub angle_deg: f32,
}

pub const BUILT_IN_WALLPAPERS: &[WallpaperPreset] = &[
    WallpaperPreset {
        id: "gradient:tahoe-light",
        label: "Tahoe Light",
        color_a: [219, 234, 254],
        color_b: [147, 197, 253],
        angle_deg: 135.0,
    },
    WallpaperPreset {
        id: "gradient:tahoe-dark",
        label: "Tahoe Dark",
        color_a: [15, 23, 42],
        color_b: [30, 58, 138],
        angle_deg: 135.0,
    },
    WallpaperPreset {
        id: "gradient:windows-bloom",
        label: "Windows Bloom",
        color_a: [37, 99, 235],
        color_b: [14, 165, 233],
        angle_deg: 145.0,
    },
    WallpaperPreset {
        id: "gradient:sequoia-dusk",
        label: "Sequoia Dusk",
        color_a: [30, 41, 59],
        color_b: [194, 65, 12],
        angle_deg: 120.0,
    },
    WallpaperPreset {
        id: "gradient:slate-studio",
        label: "Slate Studio",
        color_a: [17, 24, 39],
        color_b: [51, 65, 85],
        angle_deg: 160.0,
    },
    WallpaperPreset {
        id: "gradient:sonoma-horizon",
        label: "Sonoma Horizon",
        color_a: [15, 118, 110],
        color_b: [30, 64, 175],
        angle_deg: 130.0,
    },
];

/// Full editor state persisted inside `.recordly` files.
/// Unknown future/Recordly fields are preserved losslessly in `extra`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectEditorState {
    #[serde(default)]
    pub cursor_idle_hide: CursorIdleHideSettings,
    #[serde(default = "default_wallpaper")]
    pub wallpaper: String,
    #[serde(default = "default_shadow_intensity")]
    pub shadow_intensity: f32,
    #[serde(default)]
    pub background_blur: f32,
    #[serde(default = "default_zoom_motion_blur")]
    pub zoom_motion_blur: f32,
    #[serde(default)]
    pub zoom_motion_blur_tuning: ZoomMotionBlurTuning,
    #[serde(default = "default_true")]
    pub connect_zooms: bool,
    #[serde(default = "default_zoom_in_duration")]
    pub zoom_in_duration_ms: f64,
    #[serde(default = "default_zoom_in_overlap")]
    pub zoom_in_overlap_ms: f64,
    #[serde(default = "default_zoom_out_duration")]
    pub zoom_out_duration_ms: f64,
    #[serde(default = "default_connected_zoom_gap")]
    pub connected_zoom_gap_ms: f64,
    #[serde(default = "default_connected_zoom_duration")]
    pub connected_zoom_duration_ms: f64,
    #[serde(default)]
    pub zoom_in_easing: ZoomTransitionEasing,
    #[serde(default)]
    pub zoom_out_easing: ZoomTransitionEasing,
    #[serde(default = "default_glide_easing")]
    pub connected_zoom_easing: ZoomTransitionEasing,
    #[serde(default = "default_true")]
    pub show_cursor: bool,
    #[serde(default)]
    pub loop_cursor: bool,
    #[serde(default)]
    pub always_use_pointer_cursor: bool,
    #[serde(default)]
    pub cursor_style: CursorStyle,
    #[serde(default)]
    pub cursor_click_effect: CursorClickEffectStyle,
    #[serde(default = "default_click_effect_color")]
    pub cursor_click_effect_color: String,
    #[serde(default)]
    pub cursor_per_button_click_effects: CursorPerButtonClickEffects,
    #[serde(default = "default_one_f32")]
    pub cursor_click_effect_scale: f32,
    #[serde(default = "default_click_opacity")]
    pub cursor_click_effect_opacity: f32,
    #[serde(default = "default_click_duration_ms")]
    pub cursor_click_effect_duration_ms: f32,
    #[serde(default = "default_cursor_size")]
    pub cursor_size: f32,
    #[serde(default = "default_cursor_smoothing")]
    pub cursor_smoothing: f32,
    #[serde(default = "default_one_f32")]
    pub cursor_spring_stiffness_multiplier: f32,
    #[serde(default = "default_one_f32")]
    pub cursor_spring_damping_multiplier: f32,
    #[serde(default = "default_one_f32")]
    pub cursor_spring_mass_multiplier: f32,
    #[serde(default = "default_one_f32")]
    pub camera_spring_stiffness_multiplier: f32,
    #[serde(default = "default_one_f32")]
    pub camera_spring_damping_multiplier: f32,
    #[serde(default = "default_one_f32")]
    pub camera_spring_mass_multiplier: f32,
    #[serde(default = "default_zoom_smoothness")]
    pub zoom_smoothness: f32,
    #[serde(default)]
    pub zoom_classic_mode: bool,
    #[serde(default = "default_cursor_motion_blur")]
    pub cursor_motion_blur: f32,
    #[serde(default = "default_click_bounce")]
    pub cursor_click_bounce: f32,
    #[serde(default = "default_click_bounce_duration")]
    pub cursor_click_bounce_duration: f32,
    #[serde(default = "default_cursor_sway")]
    pub cursor_sway: f32,
    #[serde(default)]
    pub cursor_zoom_scaling: f32,
    #[serde(default = "default_border_radius_16")]
    pub border_radius: f32,
    #[serde(default = "Padding::window_default")]
    pub padding: Padding,
    #[serde(default)]
    pub crop_region: CropRegion,
    #[serde(default)]
    pub zoom_regions: Vec<ZoomRegion>,
    #[serde(default)]
    pub trim_regions: Vec<TrimRegion>,
    #[serde(default)]
    pub clip_regions: Vec<ClipRegion>,
    #[serde(default)]
    pub speed_regions: Vec<SpeedRegion>,
    #[serde(default)]
    pub annotation_regions: Vec<AnnotationRegion>,
    #[serde(default)]
    pub audio_regions: Vec<AudioRegion>,
    #[serde(default)]
    pub auto_captions: Vec<CaptionCue>,
    #[serde(default)]
    pub auto_caption_settings: AutoCaptionSettings,
    #[serde(default)]
    pub webcam: WebcamOverlaySettings,
    #[serde(default)]
    pub aspect_ratio: AspectRatio,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_source_audio_track_settings: Option<SourceAudioTrackSettings>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for ProjectEditorState {
    fn default() -> Self {
        Self {
            cursor_idle_hide: CursorIdleHideSettings::default(),
            wallpaper: default_wallpaper(),
            shadow_intensity: DEFAULT_SHADOW_INTENSITY,
            background_blur: 0.0,
            zoom_motion_blur: DEFAULT_ZOOM_MOTION_BLUR,
            zoom_motion_blur_tuning: ZoomMotionBlurTuning::default(),
            connect_zooms: true,
            zoom_in_duration_ms: DEFAULT_ZOOM_IN_DURATION_MS,
            zoom_in_overlap_ms: DEFAULT_ZOOM_IN_OVERLAP_MS,
            zoom_out_duration_ms: DEFAULT_ZOOM_OUT_DURATION_MS,
            connected_zoom_gap_ms: DEFAULT_CONNECTED_ZOOM_GAP_MS,
            connected_zoom_duration_ms: DEFAULT_CONNECTED_ZOOM_DURATION_MS,
            zoom_in_easing: ZoomTransitionEasing::Recordly,
            zoom_out_easing: ZoomTransitionEasing::Recordly,
            connected_zoom_easing: ZoomTransitionEasing::Glide,
            show_cursor: true,
            loop_cursor: false,
            always_use_pointer_cursor: false,
            cursor_style: CursorStyle::Tahoe,
            cursor_click_effect: CursorClickEffectStyle::Ring,
            cursor_click_effect_color: default_click_effect_color(),
            cursor_per_button_click_effects: CursorPerButtonClickEffects::default(),
            cursor_click_effect_scale: 1.0,
            cursor_click_effect_opacity: 0.75,
            cursor_click_effect_duration_ms: 420.0,
            cursor_size: DEFAULT_CURSOR_SIZE,
            cursor_smoothing: DEFAULT_CURSOR_SMOOTHING,
            cursor_spring_stiffness_multiplier: 1.0,
            cursor_spring_damping_multiplier: 1.0,
            cursor_spring_mass_multiplier: 1.0,
            camera_spring_stiffness_multiplier: 1.0,
            camera_spring_damping_multiplier: 1.0,
            camera_spring_mass_multiplier: 1.0,
            zoom_smoothness: DEFAULT_ZOOM_SMOOTHNESS,
            zoom_classic_mode: false,
            cursor_motion_blur: DEFAULT_CURSOR_MOTION_BLUR,
            cursor_click_bounce: DEFAULT_CURSOR_CLICK_BOUNCE,
            cursor_click_bounce_duration: DEFAULT_CURSOR_CLICK_BOUNCE_DURATION_MS,
            cursor_sway: DEFAULT_CURSOR_SWAY,
            cursor_zoom_scaling: DEFAULT_CURSOR_ZOOM_SCALING,
            border_radius: 16.0,
            padding: Padding::window_default(),
            crop_region: CropRegion::default(),
            zoom_regions: Vec::new(),
            trim_regions: Vec::new(),
            clip_regions: Vec::new(),
            speed_regions: Vec::new(),
            annotation_regions: Vec::new(),
            audio_regions: Vec::new(),
            auto_captions: Vec::new(),
            auto_caption_settings: AutoCaptionSettings::default(),
            webcam: WebcamOverlaySettings::default(),
            aspect_ratio: AspectRatio::Ratio16x9,
            default_source_audio_track_settings: Some(SourceAudioTrackSettings::default()),
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorProjectData {
    #[serde(default = "default_project_version")]
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub video_path: String,
    #[serde(default)]
    pub editor: ProjectEditorState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<crate::history::PersistedEditorHistory>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl EditorProjectData {
    pub fn new(video_path: impl Into<String>, total_duration_ms: f64) -> Self {
        let mut editor = ProjectEditorState::default();
        if total_duration_ms > 0.0 {
            editor.clip_regions.push(ClipRegion {
                id: "clip-1".to_string(),
                start_ms: 0.0,
                end_ms: total_duration_ms,
                source_start_ms: Some(0.0),
                speed: 1.0,
            });
        }
        Self {
            version: CURRENT_PROJECT_VERSION,
            project_id: Some(uuid::Uuid::new_v4().to_string()),
            video_path: video_path.into(),
            editor,
            history: None,
            extra: Map::new(),
        }
    }

    /// Loads a `.recordly` or `.recora` project file from disk and performs automatic
    /// legacy `trimRegions` -> `clipRegions` migration when needed.
    pub fn load_from_path(path: &Path, known_duration_ms: Option<f64>) -> Result<Self, ProjectError> {
        let raw = fs::read_to_string(path).map_err(|source| ProjectError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_json_str(&raw, known_duration_ms)
    }

    pub fn from_json_str(
        raw: &str,
        known_duration_ms: Option<f64>,
    ) -> Result<Self, ProjectError> {
        let mut data: Self = serde_json::from_str(raw)?;
        if data.version == 0 || data.version > 10 {
            return Err(ProjectError::UnsupportedVersion(data.version));
        }
        if data.video_path.trim().is_empty() {
            return Err(ProjectError::MissingVideoPath);
        }
        data.migrate_legacy_trims(known_duration_ms);
        Ok(data)
    }

    /// Saves atomically via a temporary sibling file and rename so crashes never corrupt projects.
    pub fn save_to_path(&mut self, path: &Path, total_duration_ms: f64) -> Result<(), ProjectError> {
        self.version = CURRENT_PROJECT_VERSION;
        if !self.editor.clip_regions.is_empty() && total_duration_ms > 0.0 {
            self.editor.trim_regions =
                clips_to_trims(&self.editor.clip_regions, total_duration_ms);
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| ProjectError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let json = serde_json::to_string_pretty(self)?;
        let tmp_path = path.with_extension("recordly.tmp");
        fs::write(&tmp_path, json).map_err(|source| ProjectError::Io {
            path: tmp_path.clone(),
            source,
        })?;
        fs::rename(&tmp_path, path).map_err(|source| ProjectError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(())
    }

    /// Migrates v1 Recordly projects that stored only `trimRegions` into explicit `clipRegions`.
    pub fn migrate_legacy_trims(&mut self, known_duration_ms: Option<f64>) {
        if !self.editor.clip_regions.is_empty() {
            return;
        }
        let inferred_duration = known_duration_ms.unwrap_or_else(|| {
            let max_trim = self
                .editor
                .trim_regions
                .iter()
                .map(|t| t.end_ms)
                .fold(0.0_f64, f64::max);
            let max_zoom = self
                .editor
                .zoom_regions
                .iter()
                .map(|z| z.end_ms)
                .fold(0.0_f64, f64::max);
            max_trim.max(max_zoom)
        });
        if inferred_duration > 0.0 {
            self.editor.clip_regions =
                trims_to_clips(&self.editor.trim_regions, inferred_duration);
        }
    }
}

/// Converts legacy Recordly `TrimRegion` gaps into kept `ClipRegion` segments.
pub fn trims_to_clips(trims: &[TrimRegion], total_duration_ms: f64) -> Vec<ClipRegion> {
    if total_duration_ms <= 0.0 {
        return Vec::new();
    }
    if trims.is_empty() {
        return vec![ClipRegion {
            id: "clip-1".to_string(),
            start_ms: 0.0,
            end_ms: total_duration_ms,
            source_start_ms: Some(0.0),
            speed: 1.0,
        }];
    }
    let mut sorted = trims.to_vec();
    sorted.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));

    let mut clips = Vec::new();
    let mut cursor = 0.0_f64;
    let mut next_id = 1_usize;
    for trim in sorted {
        let start = trim.start_ms.clamp(0.0, total_duration_ms);
        let end = trim.end_ms.clamp(0.0, total_duration_ms);
        if start > cursor {
            clips.push(ClipRegion {
                id: format!("clip-{next_id}"),
                start_ms: cursor,
                end_ms: start,
                source_start_ms: Some(cursor),
                speed: 1.0,
            });
            next_id += 1;
        }
        cursor = cursor.max(end);
    }
    if cursor < total_duration_ms {
        clips.push(ClipRegion {
            id: format!("clip-{next_id}"),
            start_ms: cursor,
            end_ms: total_duration_ms,
            source_start_ms: Some(cursor),
            speed: 1.0,
        });
    }
    clips
}

/// Converts kept `ClipRegion` segments back into Recordly-compatible `TrimRegion` gaps.
pub fn clips_to_trims(clips: &[ClipRegion], total_duration_ms: f64) -> Vec<TrimRegion> {
    if clips.is_empty() || total_duration_ms <= 0.0 {
        return Vec::new();
    }
    let mut spans: Vec<(f64, f64)> = clips
        .iter()
        .map(|c| (c.source_start(), c.source_end()))
        .filter(|(s, e)| e > s)
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut trims = Vec::new();
    let mut cursor = 0.0_f64;
    let mut next_id = 1_usize;
    for (s, e) in spans {
        if s > cursor {
            trims.push(TrimRegion {
                id: format!("trim-gap-{next_id}"),
                start_ms: cursor,
                end_ms: s.min(total_duration_ms),
            });
            next_id += 1;
        }
        cursor = cursor.max(e);
    }
    if cursor < total_duration_ms {
        trims.push(TrimRegion {
            id: format!("trim-gap-{next_id}"),
            start_ms: cursor,
            end_ms: total_duration_ms,
        });
    }
    trims
}

fn default_project_version() -> u32 {
    CURRENT_PROJECT_VERSION
}
fn default_true() -> bool {
    true
}
fn default_one_f32() -> f32 {
    1.0
}
fn default_one_f64() -> f64 {
    1.0
}
fn default_one_u32() -> u32 {
    1
}
fn default_fifty() -> f32 {
    50.0
}
fn default_wallpaper() -> String {
    "gradient:tahoe-dark".to_string()
}
fn default_shadow_intensity() -> f32 {
    DEFAULT_SHADOW_INTENSITY
}
fn default_zoom_motion_blur() -> f32 {
    DEFAULT_ZOOM_MOTION_BLUR
}
fn default_zoom_in_duration() -> f64 {
    DEFAULT_ZOOM_IN_DURATION_MS
}
fn default_zoom_in_overlap() -> f64 {
    DEFAULT_ZOOM_IN_OVERLAP_MS
}
fn default_zoom_out_duration() -> f64 {
    DEFAULT_ZOOM_OUT_DURATION_MS
}
fn default_connected_zoom_gap() -> f64 {
    DEFAULT_CONNECTED_ZOOM_GAP_MS
}
fn default_connected_zoom_duration() -> f64 {
    DEFAULT_CONNECTED_ZOOM_DURATION_MS
}
fn default_glide_easing() -> ZoomTransitionEasing {
    ZoomTransitionEasing::Glide
}
fn default_click_effect_color() -> String {
    "#3B82F6".to_string()
}
fn default_click_opacity() -> f32 {
    0.75
}
fn default_click_duration_ms() -> f32 {
    420.0
}
fn default_click_bounce() -> f32 {
    DEFAULT_CURSOR_CLICK_BOUNCE
}
fn default_click_bounce_duration() -> f32 {
    DEFAULT_CURSOR_CLICK_BOUNCE_DURATION_MS
}
fn default_cursor_size() -> f32 {
    DEFAULT_CURSOR_SIZE
}
fn default_cursor_smoothing() -> f32 {
    DEFAULT_CURSOR_SMOOTHING
}
fn default_zoom_smoothness() -> f32 {
    DEFAULT_ZOOM_SMOOTHNESS
}
fn default_cursor_motion_blur() -> f32 {
    DEFAULT_CURSOR_MOTION_BLUR
}
fn default_cursor_sway() -> f32 {
    DEFAULT_CURSOR_SWAY
}
fn default_border_radius_16() -> f32 {
    16.0
}
fn default_border_radius_8() -> f32 {
    8.0
}
fn default_idle_delay_ms() -> f64 {
    2500.0
}
fn default_idle_fade_ms() -> f64 {
    300.0
}
fn default_max_dir_blur() -> f32 {
    41.8
}
fn default_pan_response() -> f32 {
    11.0
}
fn default_zoom_response() -> f32 {
    9.0
}
fn default_zoom_safe_zone() -> f32 {
    6.0
}
fn default_figure_color() -> String {
    "#2563EB".to_string()
}
fn default_stroke_width() -> f32 {
    4.0
}
fn default_black() -> String {
    "#000000".to_string()
}
fn default_white() -> String {
    "#FFFFFF".to_string()
}
fn default_transparent() -> String {
    "transparent".to_string()
}
fn default_annotation_font_size() -> f32 {
    32.0
}
fn default_font_family() -> String {
    "DM Sans".to_string()
}
fn default_bold() -> String {
    "bold".to_string()
}
fn default_normal() -> String {
    "normal".to_string()
}
fn default_none_str() -> String {
    "none".to_string()
}
fn default_center() -> String {
    "center".to_string()
}
fn default_auto_lang() -> String {
    "auto".to_string()
}
fn default_caption_font_size() -> f32 {
    30.0
}
fn default_caption_bottom_offset() -> f32 {
    3.0
}
fn default_caption_max_width() -> f32 {
    62.0
}
fn default_webcam_size() -> f32 {
    DEFAULT_WEBCAM_SIZE
}
fn default_webcam_roundness() -> f32 {
    DEFAULT_WEBCAM_ROUNDNESS
}
fn default_webcam_shadow() -> f32 {
    DEFAULT_WEBCAM_SHADOW
}
fn default_webcam_margin() -> f32 {
    DEFAULT_WEBCAM_MARGIN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_trim_regions_into_clips_and_round_trips() {
        let legacy_json = r#"{
            "version": 1,
            "videoPath": "C:\\Users\\Demo\\Videos\\demo.mp4",
            "editor": {
                "wallpaper": "/wallpapers/tahoe-light.jpg",
                "trimRegions": [
                    { "id": "t1", "startMs": 0, "endMs": 2000 },
                    { "id": "t2", "startMs": 8000, "endMs": 10000 }
                ],
                "zoomRegions": [
                    { "id": "z1", "startMs": 3000, "endMs": 5500, "depth": 3, "focus": { "cx": 0.4, "cy": 0.6 } }
                ],
                "unknownFutureFlag": 42
            }
        }"#;

        let project = EditorProjectData::from_json_str(legacy_json, Some(15_000.0))
            .expect("legacy project should parse");
        assert_eq!(project.editor.clip_regions.len(), 2);
        assert_eq!(project.editor.clip_regions[0].start_ms, 2000.0);
        assert_eq!(project.editor.clip_regions[0].end_ms, 8000.0);
        assert_eq!(project.editor.clip_regions[1].start_ms, 10_000.0);
        assert_eq!(project.editor.clip_regions[1].end_ms, 15_000.0);
        assert_eq!(
            project.editor.extra.get("unknownFutureFlag"),
            Some(&Value::from(42))
        );

        let trims = clips_to_trims(&project.editor.clip_regions, 15_000.0);
        assert_eq!(trims.len(), 2);
        assert_eq!(trims[0].start_ms, 0.0);
        assert_eq!(trims[0].end_ms, 2000.0);
        assert_eq!(trims[1].start_ms, 8000.0);
        assert_eq!(trims[1].end_ms, 10_000.0);
    }

    #[test]
    fn rejects_missing_video_path() {
        let bad = r#"{"version": 2, "videoPath": "   ", "editor": {}}"#;
        let err = EditorProjectData::from_json_str(bad, None).unwrap_err();
        assert!(matches!(err, ProjectError::MissingVideoPath));
    }
}
