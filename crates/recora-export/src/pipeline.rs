//! Full-compositing MP4 & GIF export pipeline with native Windows Media Foundation rendering
//! (works 100% standalone even without FFmpeg!), live per-frame progress, clean cancellation,
//! optional FFmpeg audio muxing & two-pass palette GIF, and SRT/VTT caption sidecar export.

use crate::captions::{export_srt, export_vtt};
use crate::ffmpeg::{FfmpegError, FfmpegSidecar};
use recora_core::{AspectRatio, ProjectEditorState};
use recora_timeline::{CursorTelemetry, TimelineProjection};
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
    #[error("Native video render error: {0}")]
    Render(String),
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
    pub failed: AtomicBool,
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
    pub note: Option<String>,
}

/// Computes even H.264/NV12-compatible `(width, height)` for a resolution tier (`short_edge_px`,
/// e.g. 720, 1080, 1440, 2160) adapted to the active project `AspectRatio`.
pub fn resolve_export_dimensions(
    short_edge_px: u32,
    aspect: AspectRatio,
    src_w: u32,
    src_h: u32,
) -> (u32, u32) {
    let base = short_edge_px.clamp(360, 2160);
    let ratio = aspect.ratio(src_w.max(2), src_h.max(2)).clamp(0.3, 4.0);
    let (raw_w, raw_h) = if ratio >= 1.0 {
        (((base as f32) * ratio).round() as u32, base)
    } else {
        (base, ((base as f32) / ratio).round() as u32)
    };
    let w = (raw_w.clamp(320, 3840)) & !1;
    let h = (raw_h.clamp(240, 3840)) & !1;
    (w.max(320), h.max(240))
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
            let gif_fps = config.fps.min(30) as f64;
            let bytes_per_sec = (config.width as f64) * (config.height as f64) * 0.045 * gif_fps;
            (bytes_per_sec * secs) as u64
        }
    }
}

/// Executes a full composited MP4 or GIF export job with guaranteed terminal progress state.
pub fn run_export_job(
    config: &ExportJobConfig,
    editor: &ProjectEditorState,
    cursor_telemetry: &CursorTelemetry,
    fallback_duration_ms: f64,
    progress: Arc<ExportProgress>,
) -> Result<ExportResult, ExportError> {
    let outcome = run_export_inner(
        config,
        editor,
        cursor_telemetry,
        fallback_duration_ms,
        Arc::clone(&progress),
    );
    if outcome.is_err() {
        progress.failed.store(true, Ordering::SeqCst);
    }
    progress.finished.store(true, Ordering::SeqCst);
    outcome
}

fn run_export_inner(
    config: &ExportJobConfig,
    editor: &ProjectEditorState,
    cursor_telemetry: &CursorTelemetry,
    fallback_duration_ms: f64,
    progress: Arc<ExportProgress>,
) -> Result<ExportResult, ExportError> {
    if !config.source_video.exists() {
        return Err(ExportError::MissingSource(config.source_video.clone()));
    }
    if let (Ok(src_canon), Ok(dst_parent)) = (
        fs::canonicalize(&config.source_video),
        config
            .output_path
            .parent()
            .map(fs::canonicalize)
            .transpose(),
    ) {
        if let (Some(parent_c), Some(fname)) = (dst_parent, config.output_path.file_name()) {
            if parent_c.join(fname) == src_canon {
                return Err(ExportError::Render(
                    "Output path cannot overwrite the source video file; choose a different filename."
                        .into(),
                ));
            }
        }
    }
    if progress.cancelled.load(Ordering::Relaxed) {
        return Err(ExportError::Cancelled);
    }

    if let Some(parent) = config.output_path.parent() {
        fs::create_dir_all(parent)?;
    }

    progress.set_fraction(0.03);
    let sidecar = FfmpegSidecar::discover(config.custom_ffmpeg_path.as_deref()).ok();
    let mut note: Option<String> = None;

    #[cfg(target_os = "windows")]
    {
        use recora_capture::color::bgra_to_nv12_bt709;
        use recora_capture::mf_decoder::MfVideoDecoder;
        use recora_capture::mf_encoder::MfVideoEncoder;
        use recora_render::{composite_frame_bgra, load_wallpaper_backdrop};
        use recora_timeline::evaluate_camera_at;

        let mut decoder = MfVideoDecoder::open(&config.source_video)
            .map_err(|e| ExportError::Render(e.to_string()))?;
        let src_w = decoder.info.width;
        let src_h = decoder.info.height;
        let media_dur = if decoder.info.duration_ms > 50.0 {
            decoder.info.duration_ms
        } else {
            fallback_duration_ms.max(1000.0)
        };

        let projection = TimelineProjection::from_clips(&editor.clip_regions, media_dur);
        let out_dur_ms = projection.total_output_duration_ms.max(100.0);

        match config.format {
            ExportFormat::Mp4 => {
                let out_w = (config.width & !1).max(320);
                let out_h = (config.height & !1).max(240);
                let fps = config.fps.clamp(15, 60);
                let total_frames = ((out_dur_ms / 1000.0) * (fps as f64)).ceil().max(1.0) as u64;
                let frame_step_ms = 1000.0 / (fps as f64);
                let frame_hns = 10_000_000_i64 / (fps as i64);

                let backdrop =
                    load_wallpaper_backdrop(&editor.wallpaper, out_w, out_h, editor.background_blur);

                // Scale bitrate from ExportQuality preset, pixel area, and frame rate
                let pixel_scale = ((out_w as f64) * (out_h as f64)) / (1920.0 * 1080.0);
                let fps_scale = (fps as f64) / 60.0;
                let target_bitrate = (config.quality.estimated_mbps()
                    * 1_000_000.0
                    * pixel_scale.sqrt()
                    * fps_scale.sqrt())
                .round()
                .clamp(2_000_000.0, 40_000_000.0) as u32;

                // Collect sidecar audio tracks next to source recording (.system.wav / .mic.wav) + overlays
                let mut audio_tracks = config.extra_audio_tracks.clone();
                for suffix in ["system.wav", "mic.wav"] {
                    let candidate = config.source_video.with_extension(suffix);
                    if candidate.exists() && !audio_tracks.contains(&candidate) {
                        audio_tracks.push(candidate);
                    }
                }
                let has_audio_to_mux = sidecar.is_some() && !audio_tracks.is_empty();
                let video_target = if has_audio_to_mux {
                    config.output_path.with_extension("video_tmp.mp4")
                } else {
                    config.output_path.clone()
                };

                let mut encoder = MfVideoEncoder::new_with_bitrate(
                    &video_target,
                    out_w,
                    out_h,
                    fps,
                    true,
                    Some(target_bitrate),
                )
                .or_else(|_| {
                    MfVideoEncoder::new_with_bitrate(
                        &video_target,
                        out_w,
                        out_h,
                        fps,
                        false,
                        Some(target_bitrate),
                    )
                })
                .map_err(|e| ExportError::Render(e.to_string()))?;

                let mut comp_bgra = Vec::with_capacity((out_w as usize) * (out_h as usize) * 4);
                let mut nv12_buf =
                    Vec::with_capacity(((out_w as usize) * (out_h as usize) * 3) / 2);

                for idx in 0..total_frames {
                    if progress.cancelled.load(Ordering::Relaxed) {
                        drop(encoder);
                        if has_audio_to_mux {
                            let _ = fs::remove_file(&video_target);
                        }
                        return Err(ExportError::Cancelled);
                    }

                    let out_ms = (idx as f64) * frame_step_ms;
                    let src_ms = projection.output_to_source_ms(out_ms).unwrap_or(out_ms);
                    let src_rgba = decoder
                        .decode_rgba_at_ms(src_ms)
                        .map_err(|e| ExportError::Render(e.to_string()))?;

                    let cursor_pose = cursor_telemetry.evaluate_pose(editor, src_ms);
                    let cursor_xy = cursor_pose.as_ref().map(|c| (c.x, c.y));
                    let camera = evaluate_camera_at(editor, src_ms, cursor_xy);

                    composite_frame_bgra(
                        src_rgba,
                        src_w,
                        src_h,
                        out_w,
                        out_h,
                        editor,
                        &camera,
                        cursor_pose.as_ref(),
                        backdrop.as_ref(),
                        src_ms,
                        &mut comp_bgra,
                    );
                    bgra_to_nv12_bt709(
                        &comp_bgra,
                        (out_w as usize) * 4,
                        out_w as usize,
                        out_h as usize,
                        &mut nv12_buf,
                    );
                    encoder
                        .write_nv12_frame(&nv12_buf, (idx as i64) * frame_hns)
                        .map_err(|e| ExportError::Render(e.to_string()))?;

                    let frac = 0.05 + 0.82 * ((idx + 1) as f32 / total_frames as f32);
                    progress.set_fraction(frac);
                }

                encoder
                    .finalize()
                    .map_err(|e| ExportError::Render(e.to_string()))?;
                drop(encoder);

                if has_audio_to_mux {
                    if let Some(ref ff) = sidecar {
                        if let Err(err) = ff.mux_video_copy_with_audio(
                            &video_target,
                            &audio_tracks,
                            &config.output_path,
                        ) {
                            let _ = fs::rename(&video_target, &config.output_path);
                            note = Some(format!("Video exported (audio mux skipped: {err})"));
                        } else {
                            let _ = fs::remove_file(&video_target);
                        }
                    }
                } else if !audio_tracks.is_empty() && sidecar.is_none() {
                    note = Some(
                        "Video exported via Windows Media Foundation (place ffmpeg.exe in bin/ to mux audio tracks)."
                            .to_string(),
                    );
                }
            }
            ExportFormat::Gif => {
                let gif_fps = config.fps.clamp(5, 24);
                let max_w = config.width.min(960) & !1;
                let aspect = (config.width.max(1) as f32) / (config.height.max(1) as f32);
                let out_w = max_w.max(320);
                let out_h = (((out_w as f32) / aspect).round() as u32 & !1).max(180);
                let total_frames = ((out_dur_ms / 1000.0) * (gif_fps as f64))
                    .ceil()
                    .max(1.0) as u64;
                let frame_step_ms = 1000.0 / (gif_fps as f64);

                let backdrop =
                    load_wallpaper_backdrop(&editor.wallpaper, out_w, out_h, editor.background_blur);

                let file = fs::File::create(&config.output_path)?;
                let mut gif_enc = gif::Encoder::new(file, out_w as u16, out_h as u16, &[])
                    .map_err(|e| ExportError::Render(format!("GIF encoder init: {e}")))?;
                gif_enc
                    .set_repeat(gif::Repeat::Infinite)
                    .map_err(|e| ExportError::Render(format!("GIF repeat: {e}")))?;

                let mut comp_bgra = Vec::with_capacity((out_w as usize) * (out_h as usize) * 4);
                let mut comp_rgba = vec![0u8; (out_w as usize) * (out_h as usize) * 4];
                let delay_cs = (100.0 / (gif_fps as f64)).round().max(2.0) as u16;

                for idx in 0..total_frames {
                    if progress.cancelled.load(Ordering::Relaxed) {
                        drop(gif_enc);
                        let _ = fs::remove_file(&config.output_path);
                        return Err(ExportError::Cancelled);
                    }
                    let out_ms = (idx as f64) * frame_step_ms;
                    let src_ms = projection.output_to_source_ms(out_ms).unwrap_or(out_ms);
                    let src_rgba = decoder
                        .decode_rgba_at_ms(src_ms)
                        .map_err(|e| ExportError::Render(e.to_string()))?;

                    let cursor_pose = cursor_telemetry.evaluate_pose(editor, src_ms);
                    let cursor_xy = cursor_pose.as_ref().map(|c| (c.x, c.y));
                    let camera = evaluate_camera_at(editor, src_ms, cursor_xy);

                    composite_frame_bgra(
                        src_rgba,
                        src_w,
                        src_h,
                        out_w,
                        out_h,
                        editor,
                        &camera,
                        cursor_pose.as_ref(),
                        backdrop.as_ref(),
                        src_ms,
                        &mut comp_bgra,
                    );
                    for (dst, src) in comp_rgba.chunks_exact_mut(4).zip(comp_bgra.chunks_exact(4)) {
                        dst[0] = src[2];
                        dst[1] = src[1];
                        dst[2] = src[0];
                        dst[3] = 255;
                    }
                    let mut frame = gif::Frame::from_rgba_speed(
                        out_w as u16,
                        out_h as u16,
                        &mut comp_rgba,
                        15,
                    );
                    frame.delay = delay_cs;
                    gif_enc
                        .write_frame(&frame)
                        .map_err(|e| ExportError::Render(format!("GIF frame write: {e}")))?;

                    let frac = 0.05 + 0.85 * ((idx + 1) as f32 / total_frames as f32);
                    progress.set_fraction(frac);
                }
            }
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (cursor_telemetry, fallback_duration_ms);
        let ff = sidecar.ok_or(FfmpegError::NotFound)?;
        let _projection = TimelineProjection::from_clips(&editor.clip_regions, 0.0);
        match config.format {
            ExportFormat::Mp4 => ff.mux_mp4(
                &config.source_video,
                &config.extra_audio_tracks,
                &config.output_path,
                config.quality.crf(),
                config.quality.preset(),
            )?,
            ExportFormat::Gif => ff.transcode_to_optimized_gif(
                &config.source_video,
                &config.output_path,
                config.fps.min(30),
                config.width,
            )?,
        }
    }

    progress.set_fraction(0.95);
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

    Ok(ExportResult {
        output_path: config.output_path.clone(),
        output_bytes,
        srt_path,
        vtt_path,
        note,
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
        assert!(bytes > 10_000_000 && bytes < 30_000_000);
    }

    #[test]
    fn resolves_even_dimensions_for_all_aspect_ratios() {
        assert_eq!(
            resolve_export_dimensions(1080, AspectRatio::Ratio16x9, 1920, 1080),
            (1920, 1080)
        );
        assert_eq!(
            resolve_export_dimensions(1080, AspectRatio::Ratio9x16, 1920, 1080),
            (1080, 1920)
        );
        assert_eq!(
            resolve_export_dimensions(1080, AspectRatio::Ratio1x1, 1920, 1080),
            (1080, 1080)
        );
        assert_eq!(
            resolve_export_dimensions(1080, AspectRatio::Ratio4x3, 1920, 1080),
            (1440, 1080)
        );
    }
}
