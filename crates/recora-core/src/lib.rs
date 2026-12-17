//! Core domain models, `.recordly` project serialization/migration, undo/redo history,
//! local recording library index, keyboard shortcuts, and application settings for RecoRA.

pub mod history;
pub mod library;
pub mod project;
pub mod settings;
pub mod shortcuts;

pub use history::{EditorHistory, PersistedEditorHistory};
pub use library::{RecordingEntry, RecordingLibrary};
pub use project::{
    AnnotationPosition, AnnotationRegion, AnnotationSize, AnnotationTextStyle, AnnotationType,
    ArrowDirection, AspectRatio, AudioRegion, AutoCaptionAnimation, AutoCaptionSettings,
    AutoCaptionStyle, BlurMode, CaptionCue, CaptionCueWord, CaptureSourceKind, ClipRegion,
    CropRegion, CursorClickEffectButton, CursorClickEffectOverride, CursorClickEffectStyle,
    CursorIdleHideSettings, CursorPerButtonClickEffects, CursorStyle, CursorVisualType,
    EditorProjectData, FigureData, Padding, ProjectEditorState, SourceAudioTrackSetting,
    SourceAudioTrackSettings, SpeedRegion, TrimRegion, WallpaperPreset, WebcamCorner,
    WebcamOverlaySettings, WebcamPositionPreset, WebcamPreviewFrame, WebcamShape, ZoomDepth,
    ZoomFocus, ZoomMotionBlurTuning, ZoomRegion, ZoomTransitionEasing, BUILT_IN_WALLPAPERS,
    CURRENT_PROJECT_VERSION,
};
pub use settings::{AppSettings, RecordingPreferences, ThemePreference};
pub use shortcuts::{ShortcutAction, ShortcutBinding, ShortcutsConfig};
