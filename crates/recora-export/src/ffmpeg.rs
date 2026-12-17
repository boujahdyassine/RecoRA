//! Bundled minimal FFmpeg / FFprobe sidecar locator, media metadata prober,
//! hardware-assisted MP4 muxing, and two-pass palette-optimized GIF export.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum FfmpegError {
    #[error("FFmpeg executable not found (checked bundled sidecar and system PATH)")]
    NotFound,
    #[error("Failed to spawn FFmpeg process: {0}")]
    Spawn(#[from] std::io::Error),
    #[error("FFmpeg exited with status {code}: {stderr}")]
    Failed { code: i32, stderr: String },
    #[error("Failed to parse ffprobe metadata: {0}")]
    ProbeParse(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaProbeInfo {
    pub width: u32,
    pub height: u32,
    pub duration_ms: f64,
    pub fps: f64,
    pub has_audio: bool,
}

#[derive(Debug, Clone)]
pub struct FfmpegSidecar {
    pub ffmpeg_path: PathBuf,
    pub ffprobe_path: Option<PathBuf>,
}

impl FfmpegSidecar {
    /// Resolves `ffmpeg.exe` in order: user override -> sibling `bin/ffmpeg.exe` next to `RecoRA.exe`
    /// -> same folder as `RecoRA.exe` -> system `PATH`.
    pub fn discover(custom_override: Option<&Path>) -> Result<Self, FfmpegError> {
        let exe_name = if cfg!(target_os = "windows") {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        };
        let probe_name = if cfg!(target_os = "windows") {
            "ffprobe.exe"
        } else {
            "ffprobe"
        };

        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(p) = custom_override {
            candidates.push(p.to_path_buf());
        }
        if let Ok(curr_exe) = std::env::current_exe() {
            if let Some(dir) = curr_exe.parent() {
                candidates.push(dir.join("bin").join(exe_name));
                candidates.push(dir.join(exe_name));
            }
        }
        candidates.push(PathBuf::from(exe_name));

        for candidate in candidates {
            let ok = Command::new(&candidate)
                .arg("-version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if ok {
                let probe = candidate
                    .parent()
                    .map(|p| p.join(probe_name))
                    .filter(|p| p.exists())
                    .or_else(|| Some(PathBuf::from(probe_name)));
                return Ok(Self {
                    ffmpeg_path: candidate,
                    ffprobe_path: probe,
                });
            }
        }

        Err(FfmpegError::NotFound)
    }

    pub fn probe(&self, media_path: &Path) -> Result<MediaProbeInfo, FfmpegError> {
        let probe_bin = self
            .ffprobe_path
            .as_deref()
            .unwrap_or_else(|| Path::new("ffprobe"));
        let output = Command::new(probe_bin)
            .args([
                "-v",
                "quiet",
                "-print_format",
                "json",
                "-show_format",
                "-show_streams",
            ])
            .arg(media_path)
            .output()?;

        if !output.status.success() {
            return Err(FfmpegError::Failed {
                code: output.status.code().unwrap_or(-1),
                stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            });
        }

        let json: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|e| FfmpegError::ProbeParse(e.to_string()))?;

        let mut width = 1920u32;
        let mut height = 1080u32;
        let mut fps = 60.0f64;
        let mut has_audio = false;

        if let Some(streams) = json.get("streams").and_then(|s| s.as_array()) {
            for s in streams {
                match s.get("codec_type").and_then(|c| c.as_str()) {
                    Some("video") => {
                        width = s.get("width").and_then(|v| v.as_u64()).unwrap_or(1920) as u32;
                        height = s.get("height").and_then(|v| v.as_u64()).unwrap_or(1080) as u32;
                        if let Some(rate) = s.get("r_frame_rate").and_then(|v| v.as_str()) {
                            fps = parse_fraction(rate).unwrap_or(60.0);
                        }
                    }
                    Some("audio") => has_audio = true,
                    _ => {}
                }
            }
        }

        let duration_secs = json
            .get("format")
            .and_then(|f| f.get("duration"))
            .and_then(|d| d.as_str())
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.0);

        Ok(MediaProbeInfo {
            width,
            height,
            duration_ms: duration_secs * 1000.0,
            fps,
            has_audio,
        })
    }

    /// Extracts a 16kHz mono PCM WAV track for Whisper auto-caption transcription.
    pub fn extract_audio_16k_mono(
        &self,
        video_path: &Path,
        wav_out: &Path,
    ) -> Result<(), FfmpegError> {
        let output = Command::new(&self.ffmpeg_path)
            .args(["-y", "-i"])
            .arg(video_path)
            .args(["-vn", "-acodec", "pcm_s16le", "-ar", "16000", "-ac", "1"])
            .arg(wav_out)
            .output()?;
        if !output.status.success() {
            return Err(FfmpegError::Failed {
                code: output.status.code().unwrap_or(-1),
                stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            });
        }
        Ok(())
    }

    /// Encodes a high-efficiency two-pass palette-optimized GIF from an intermediate video.
    pub fn transcode_to_optimized_gif(
        &self,
        input_video: &Path,
        output_gif: &Path,
        fps: u32,
        max_width: u32,
    ) -> Result<(), FfmpegError> {
        let filter = format!(
            "fps={},scale='min({},iw)':-1:flags=lanczos,split[s0][s1];[s0]palettegen=max_colors=256:stats_mode=diff[p];[s1][p]paletteuse=dither=sierra2_4a",
            fps.clamp(5, 30),
            max_width.clamp(320, 1920)
        );
        let output = Command::new(&self.ffmpeg_path)
            .args(["-y", "-i"])
            .arg(input_video)
            .args(["-vf", &filter, "-loop", "0"])
            .arg(output_gif)
            .output()?;
        if !output.status.success() {
            return Err(FfmpegError::Failed {
                code: output.status.code().unwrap_or(-1),
                stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            });
        }
        Ok(())
    }

    /// Muxes the rendered video with optional system/microphone WAV sidecars into final H.264/AAC MP4.
    pub fn mux_mp4(
        &self,
        video_in: &Path,
        audio_tracks: &[PathBuf],
        output_mp4: &Path,
        crf: u8,
        preset: &str,
    ) -> Result<(), FfmpegError> {
        let mut cmd = Command::new(&self.ffmpeg_path);
        cmd.args(["-y", "-i"]).arg(video_in);

        let existing_audio: Vec<&PathBuf> = audio_tracks.iter().filter(|p| p.exists()).collect();
        for a in &existing_audio {
            cmd.arg("-i").arg(a);
        }

        if existing_audio.len() > 1 {
            let amix = format!(
                "amix=inputs={}:duration=longest:dropout_transition=2",
                existing_audio.len()
            );
            cmd.args(["-filter_complex", &amix]);
        }

        cmd.args([
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            "-preset",
            preset,
            "-crf",
            &crf.to_string(),
            "-c:a",
            "aac",
            "-b:a",
            "192k",
        ])
        .arg(output_mp4);

        let output = cmd.output()?;
        if !output.status.success() {
            return Err(FfmpegError::Failed {
                code: output.status.code().unwrap_or(-1),
                stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            });
        }
        Ok(())
    }
}

fn parse_fraction(raw: &str) -> Option<f64> {
    if let Some((n, d)) = raw.split_once('/') {
        let num: f64 = n.parse().ok()?;
        let den: f64 = d.parse().ok()?;
        if den > 0.0 {
            return Some(num / den);
        }
    }
    raw.parse::<f64>().ok()
}
