//! Export orchestration (MP4 H.264/AAC & two-pass optimized GIF), bundled FFmpeg sidecar
//! locator/probe/encoder, SRT/VTT caption sidecars, and on-demand Whisper GGML model manager.

pub mod captions;
pub mod ffmpeg;
pub mod pipeline;

pub use captions::{
    download_whisper_model, export_srt, export_vtt, parse_srt, CaptionModelSpec,
    ModelDownloadProgress, WHISPER_MODELS,
};
pub use ffmpeg::{FfmpegSidecar, MediaProbeInfo};
pub use pipeline::{
    estimate_export_size_bytes, resolve_export_dimensions, run_export_job, ExportFormat,
    ExportJobConfig, ExportProgress, ExportQuality, ExportResult,
};
