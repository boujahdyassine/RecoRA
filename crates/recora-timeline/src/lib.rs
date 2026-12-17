//! Pure deterministic timeline projection, spring camera zoom, and cursor physics engine.
//! Shared identically by the live preview viewport and the offline export renderer.

pub mod camera;
pub mod cursor;
pub mod projection;

pub use camera::{
    auto_generate_zoom_regions, evaluate_camera_at, CameraFrameState, Spring2D,
};
pub use cursor::{
    ActiveClickRipple, CursorClickEvent, CursorPose, CursorTelemetry, CursorTelemetrySample,
    MouseButton,
};
pub use projection::{split_clip_at, ProjectedClip, TimelineProjection};
