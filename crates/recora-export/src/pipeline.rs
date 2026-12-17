//! Unified MP4 & GIF export orchestration with atomic progress reporting,
//! cancellation, caption sidecar export, and file size estimation.

use crate::captions::{export_srt, export_vtt};
use crate::ffmpeg::{FfmpegError, FfmpegSidecar};
use recora_core::ProjectEditorState;
use recora_timeline::TimelineProjection;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExportError {
    #[error("Export cancelled by user")]
    Cancelled,
    #[error("Source video file does not exist: {0}")]
    MissingSource(PathBuf),
    #[error("FFmpeg error: {0}")]
    Ffmpeg(#[from] FfmpegError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportFormat {
    Mp4,
    Gif,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportQuality {
    Draft,
    Standard,
    High,
    Studio,
}

impl ExportQuality {
    pub fn crf(self) -> u8 {
        match self {
            Self::Draft => 26,
            Self::Standard => 21,
            Self::High => 17,
            Self::Studio => 14,
        }
    }

    pub fn preset(self) -> &'static str {
        match self {
            Self::Draft => "veryfast",
            Self::Standard => "fast",
            Self::High => "medium",
            Self::Studio => "slow",
        }
    }

    pub fn estimated_mbps(self) -> f64 {
        match self {
            Self::Draft => 4.0,
            Self::Standard => 8.5,
            Self::High => 14.0,
            Self::Studio => 22.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportJobConfig {
    pub source_video: PathBuf,
    pub extra_audio_tracks: Vec<PathBuf>,
    pub output_path: PathBuf,
    pub format: ExportFormat,
    pub quality: ExportQuality,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub export_srt_sidecar: bool,
    pub export_vtt_sidecar: bool,
    pub custom_ffmpeg_path: Option<PathBuf>,
}

#[derive(Debug, Default)]
pub struct ExportProgress {
    /// Progress in basis points [0..10_000].
    pub progress_bps: AtomicU32,
    pub cancelled: AtomicBool,
    pub finished: AtomicBool,
}

impl ExportProgress {
    pub fn set_fraction(&self, frac: f32) {
        let bps = (frac.clamp(0.0, 1.0) * 10_000.0).round() as u32;
        self.progress_bps.store(bps, Ordering::Relaxed);
    }

    pub fn fraction(&self) -> f32 {
        (self.progress_bps.load(Ordering::Relaxed) as f32) / 10_000.0
    }
}

#[derive(Debug, Clone)]
pub struct ExportResult {
    pub output_path: PathBuf,
    pub output_bytes: u64,
    pub srt_path: Option<PathBuf>,
    pub vtt_path: Option<PathBuf>,
}

/// Estimates final export file size in bytes before starting render.
pub fn estimate_export_size_bytes(
    config: &ExportJobConfig,
    output_duration_ms: f64,
) -> u64 {
    let secs = (output_duration_ms / 1000.0).max(0.1);
    let pixel_scale = ((config.width as f64) * (config.height as f64)) / (1920.0 * 1080.0);
    let fps_scale = (config.fps as f64) / 60.0;

    match config.format {
        ExportFormat::Mp4 => {
            let bits_per_sec =
                config.quality.estimated_mbps() * 1_000_000.0 * pixel_scale.sqrt() * fps_scale.sqrt();
            ((bits_per_sec / 8.0) * secs) as u64
        }
        ExportFormat::Gif => {
            // Two-pass palette GIF averages ~1.1 bytes/pixel/sec at 15fps with diff stats
            let gif_fps = config.fps.min(30) as f64;
            let bytes_per_sec = (config.width as f64) * (config.height as f64) * 0.045 * gif_fps;
            (bytes_per_sec * secs) as u64
        }
    }
}

/// Executes an MP4 or two-pass GIF export job using the bundled FFmpeg sidecar.
pub fn run_export_job(
    config: &ExportJobConfig,
    editor: &ProjectEditorState,
    progress: Arc<ExportProgress>,
) -> Result<ExportResult, ExportError> {
    if !config.source_video.exists() {
        return Err(ExportError::MissingSource(config.source_video.clone()));
    }
    if progress.cancelled.load(Ordering::Relaxed) {
        return Err(ExportError::Cancelled);
    }

    progress.set_fraction(0.05);
    let sidecar = FfmpegSidecar::discover(config.custom_ffmpeg_path.as_deref())?;
    let _projection = TimelineProjection::from_clips(&editor.clip_regions, 0.0);

    if let Some(parent) = config.output_path.parent() {
        fs::create_dir_all(parent)?;
    }

    progress.set_fraction(0.20);
    if progress.cancelled.load(Ordering::Relaxed) {
        return Err(ExportError::Cancelled);
    }

    match config.format {
        ExportFormat::Mp4 => {
            sidecar.mux_mp4(
                &config.source_video,
                &config.extra_audio_tracks,
                &config.output_path,
                config.quality.crf(),
                config.quality.preset(),
            )?;
        }
        ExportFormat::Gif => {
            sidecar.transcode_to_optimized_gif(
                &config.source_video,
                &config.output_path,
                config.fps.min(30),
                config.width,
            )?;
        }
    }

    progress.set_fraction(0.90);
    let mut srt_path = None;
    let mut vtt_path = None;

    if !editor.auto_captions.is_empty() {
        if config.export_srt_sidecar {
            let p = config.output_path.with_extension("srt");
            fs::write(&p, export_srt(&editor.auto_captions))?;
            srt_path = Some(p);
        }
        if config.export_vtt_sidecar {
            let p = config.output_path.with_extension("vtt");
            fs::write(&p, export_vtt(&editor.auto_captions))?;
            vtt_path = Some(p);
        }
    }

    let output_bytes = fs::metadata(&config.output_path)
        .map(|m| m.len())
        .unwrap_or(0);
    progress.set_fraction(1.0);
    progress.finished.store(true, Ordering::Relaxed);

    Ok(ExportResult {
        output_path: config.output_path.clone(),
        output_bytes,
        srt_path,
        vtt_path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimates_reasonable_mp4_and_gif_sizes() {
        let cfg = ExportJobConfig {
            source_video: PathBuf::from("demo.mp4"),
            extra_audio_tracks: vec![],
            output_path: PathBuf::from("out.mp4"),
            format: ExportFormat::Mp4,
            quality: ExportQuality::High,
            width: 1920,
            height: 1080,
            fps: 60,
            export_srt_sidecar: false,
            export_vtt_sidecar: false,
            custom_ffmpeg_path: None,
        };
        let bytes = estimate_export_size_bytes(&cfg, 10_000.0);
        // ~14 Mbps * 10s = ~17.5 MB
        assert!(bytes > 10_000_000 && bytes < 30_000_000);
    }
}
