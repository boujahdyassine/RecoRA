//! Auto-captions: on-demand Whisper GGML model downloader, SRT & WebVTT parser/exporter.

use recora_core::CaptionCue;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CaptionError {
    #[error("Unknown caption model id '{0}'")]
    UnknownModel(String),
    #[error("Download cancelled")]
    Cancelled,
    #[error("HTTP download error: {0}")]
    Http(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy)]
pub struct CaptionModelSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub filename: &'static str,
    pub download_url: &'static str,
    pub approx_bytes: u64,
    pub language_summary: &'static str,
}

pub const WHISPER_MODELS: &[CaptionModelSpec] = &[
    CaptionModelSpec {
        id: "whisper-base",
        label: "Whisper Base (GGML)",
        filename: "ggml-base.bin",
        download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
        approx_bytes: 147_951_465,
        language_summary: "Multilingual · 99 languages · Fast",
    },
    CaptionModelSpec {
        id: "whisper-small",
        label: "Whisper Small (GGML)",
        filename: "ggml-small.bin",
        download_url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
        approx_bytes: 487_601_967,
        language_summary: "Multilingual · 99 languages · Higher accuracy",
    },
];

#[derive(Debug, Default)]
pub struct ModelDownloadProgress {
    pub downloaded_bytes: AtomicU64,
    pub total_bytes: AtomicU64,
    pub cancelled: AtomicBool,
}

impl ModelDownloadProgress {
    pub fn fraction(&self) -> f32 {
        let total = self.total_bytes.load(Ordering::Relaxed);
        if total == 0 {
            return 0.0;
        }
        (self.downloaded_bytes.load(Ordering::Relaxed) as f64 / total as f64).clamp(0.0, 1.0)
            as f32
    }
}

pub fn model_file_path(models_dir: &Path, model_id: &str) -> Result<PathBuf, CaptionError> {
    let spec = WHISPER_MODELS
        .iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| CaptionError::UnknownModel(model_id.to_string()))?;
    Ok(models_dir.join(spec.filename))
}

/// Streams a Whisper GGML model on demand to `%LOCALAPPDATA%\RecoRA\models` with atomic rename.
pub fn download_whisper_model(
    models_dir: &Path,
    model_id: &str,
    progress: Arc<ModelDownloadProgress>,
) -> Result<PathBuf, CaptionError> {
    let spec = WHISPER_MODELS
        .iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| CaptionError::UnknownModel(model_id.to_string()))?;

    fs::create_dir_all(models_dir)?;
    let target = models_dir.join(spec.filename);
    if target.exists() {
        return Ok(target);
    }

    let response = ureq::get(spec.download_url)
        .call()
        .map_err(|e| CaptionError::Http(e.to_string()))?;

    let content_len = response
        .header("Content-Length")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(spec.approx_bytes);
    progress.total_bytes.store(content_len, Ordering::Relaxed);
    progress.downloaded_bytes.store(0, Ordering::Relaxed);

    let tmp_path = target.with_extension("bin.part");
    let mut out = File::create(&tmp_path)?;
    let mut reader = response.into_reader();
    let mut buf = [0u8; 65536];
    let mut total_read = 0u64;

    loop {
        if progress.cancelled.load(Ordering::Relaxed) {
            drop(out);
            let _ = fs::remove_file(&tmp_path);
            return Err(CaptionError::Cancelled);
        }
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        total_read += n as u64;
        progress
            .downloaded_bytes
            .store(total_read, Ordering::Relaxed);
    }
    out.flush()?;
    drop(out);
    fs::rename(&tmp_path, &target)?;
    Ok(target)
}

/// Formats milliseconds as SRT timestamp (`HH:MM:SS,mmm`).
fn format_srt_ts(ms: f64) -> String {
    let total_ms = ms.max(0.0).round() as u64;
    let millis = total_ms % 1000;
    let total_secs = total_ms / 1000;
    let secs = total_secs % 60;
    let mins = (total_secs / 60) % 60;
    let hours = total_secs / 3600;
    format!("{hours:02}:{mins:02}:{secs:02},{millis:03}")
}

/// Formats milliseconds as WebVTT timestamp (`HH:MM:SS.mmm`).
fn format_vtt_ts(ms: f64) -> String {
    format_srt_ts(ms).replace(',', ".")
}

pub fn export_srt(cues: &[CaptionCue]) -> String {
    let mut out = String::new();
    for (idx, cue) in cues.iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            idx + 1,
            format_srt_ts(cue.start_ms),
            format_srt_ts(cue.end_ms),
            cue.text.trim()
        ));
    }
    out
}

pub fn export_vtt(cues: &[CaptionCue]) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for cue in cues {
        out.push_str(&format!(
            "{} --> {}\n{}\n\n",
            format_vtt_ts(cue.start_ms),
            format_vtt_ts(cue.end_ms),
            cue.text.trim()
        ));
    }
    out
}

pub fn parse_srt(raw: &str) -> Vec<CaptionCue> {
    let normalized = raw.replace("\r\n", "\n");
    let mut cues = Vec::new();
    for (idx, block) in normalized.split("\n\n").enumerate() {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.len() < 2 {
            continue;
        }
        let ts_idx = if lines[0].contains("-->") { 0 } else { 1 };
        if ts_idx >= lines.len() || !lines[ts_idx].contains("-->") {
            continue;
        }
        let Some((left, right)) = lines[ts_idx].split_once("-->") else {
            continue;
        };
        let (Some(start_ms), Some(end_ms)) = (
            parse_timestamp_ms(left.trim()),
            parse_timestamp_ms(right.trim()),
        ) else {
            continue;
        };
        let text = lines[ts_idx + 1..].join("\n");
        if text.is_empty() {
            continue;
        }
        cues.push(CaptionCue {
            id: format!("cue-{}", idx + 1),
            start_ms,
            end_ms: end_ms.max(start_ms + 100.0),
            text,
            words: None,
        });
    }
    cues
}

fn parse_timestamp_ms(ts: &str) -> Option<f64> {
    let clean = ts.split_whitespace().next()?;
    let (hms, ms_str) = clean.replace('.', ",").split_once(',').map(|(a, b)| (a.to_string(), b.to_string()))?;
    let parts: Vec<&str> = hms.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let h: f64 = parts[0].parse().ok()?;
    let m: f64 = parts[1].parse().ok()?;
    let s: f64 = parts[2].parse().ok()?;
    let ms: f64 = ms_str.parse().ok()?;
    Some(((h * 3600.0 + m * 60.0 + s) * 1000.0) + ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srt_and_vtt_round_trip_accurately() {
        let cues = vec![
            CaptionCue {
                id: "c1".into(),
                start_ms: 1250.0,
                end_ms: 3750.0,
                text: "Welcome to RecoRA".into(),
                words: None,
            },
            CaptionCue {
                id: "c2".into(),
                start_ms: 4000.0,
                end_ms: 6200.0,
                text: "Built in native Rust".into(),
                words: None,
            },
        ];

        let srt = export_srt(&cues);
        assert!(srt.contains("00:00:01,250 --> 00:00:03,750"));
        let parsed = parse_srt(&srt);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].text, "Welcome to RecoRA");
        assert!((parsed[1].end_ms - 6200.0).abs() < 1.0);

        let vtt = export_vtt(&cues);
        assert!(vtt.starts_with("WEBVTT"));
        assert!(vtt.contains("00:00:04.000 --> 00:00:06.200"));
    }
}
