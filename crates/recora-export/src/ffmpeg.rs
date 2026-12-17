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

#[cfg(target_os = "windows")]
fn configure_command(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW)
}

#[cfg(not(target_os = "windows"))]
fn configure_command(cmd: &mut Command) -> &mut Command {
    cmd
}

impl FfmpegSidecar {
    /// Resolves `ffmpeg.exe` in order: user override -> sibling `bin/ffmpeg.exe` next to `RecoRA.exe`
    /// -> same folder as `RecoRA.exe` -> `%LOCALAPPDATA%\RecoRA\bin\ffmpeg.exe` -> system `PATH`.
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
                if let Some(parent) = dir.parent() {
                    candidates.push(parent.join("bin").join(exe_name));
                }
            }
        }
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            candidates.push(
                PathBuf::from(local_app_data)
                    .join("RecoRA")
                    .join("bin")
                    .join(exe_name),
            );
        }
        candidates.push(PathBuf::from(exe_name));

        for candidate in candidates {
            let mut cmd = Command::new(&candidate);
            configure_command(&mut cmd);
            let ok = cmd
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
        let mut cmd = Command::new(probe_bin);
        configure_command(&mut cmd);
        let output = cmd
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
        let mut cmd = Command::new(&self.ffmpeg_path);
        configure_command(&mut cmd);
        let output = cmd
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
        let mut cmd = Command::new(&self.ffmpeg_path);
        configure_command(&mut cmd);
        let output = cmd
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

    /// Muxes an already-composited H.264 video (`-c:v copy`) with audio sidecars into MP4.
    pub fn mux_video_copy_with_audio(
        &self,
        video_in: &Path,
        audio_tracks: &[PathBuf],
        output_mp4: &Path,
    ) -> Result<(), FfmpegError> {
        let existing_audio: Vec<&PathBuf> = audio_tracks.iter().filter(|p| p.exists()).collect();
        if existing_audio.is_empty() {
            std::fs::copy(video_in, output_mp4)?;
            return Ok(());
        }

        let mut cmd = Command::new(&self.ffmpeg_path);
        configure_command(&mut cmd);
        cmd.args(["-y", "-i"]).arg(video_in);
        for a in &existing_audio {
            cmd.arg("-i").arg(a);
        }

        if existing_audio.len() > 1 {
            let amix = format!(
                "amix=inputs={}:duration=shortest:dropout_transition=2[aout]",
                existing_audio.len()
            );
            cmd.args(["-filter_complex", &amix, "-map", "0:v:0", "-map", "[aout]"]);
        } else {
            cmd.args(["-map", "0:v:0", "-map", "1:a:0"]);
        }

        cmd.args([
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-shortest",
            "-movflags",
            "+faststart",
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
        configure_command(&mut cmd);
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
