//! Native Windows 10 64-bit capture engine for RecoRA:
//! - Display / Window / Custom Area enumeration via Win32 & DWM
//! - Screen recording via Windows Graphics Capture (WGC) with D3D11 staging ring
//! - Hardware/software H.264 MP4 encoding via Windows Media Foundation
//! - System loopback & microphone audio capture via WASAPI
//! - 120Hz Win32 cursor shape & click telemetry monitor

pub mod color;
#[cfg(target_os = "windows")]
pub mod cursor_monitor;
#[cfg(target_os = "windows")]
pub mod mf_decoder;
#[cfg(target_os = "windows")]
pub mod mf_encoder;
#[cfg(target_os = "windows")]
pub mod sources;
pub mod video_player;
#[cfg(target_os = "windows")]
pub mod wasapi;
#[cfg(target_os = "windows")]
pub mod wgc;

pub use video_player::{PreviewFrame, PreviewVideoPlayer};

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Instant;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CaptureError {
    #[error("Capture engine is only supported on Windows 10 64-bit")]
    UnsupportedPlatform,
    #[error("A recording session is already active")]
    AlreadyRecording,
    #[error("No active recording session")]
    NotRecording,
    #[error("Native Windows API failure: {0}")]
    Native(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureSourceKind {
    Display { monitor_handle: isize, is_primary: bool },
    Window { hwnd: isize },
    Area { monitor_handle: isize, crop: CaptureRect },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureSource {
    pub id: String,
    pub name: String,
    pub bounds: CaptureRect,
    pub kind: CaptureSourceKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_loopback: bool,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingSessionConfig {
    pub source: CaptureSource,
    pub output_dir: PathBuf,
    pub fps: u32,
    pub capture_system_audio: bool,
    pub capture_microphone: bool,
    pub microphone_device_id: Option<String>,
    pub record_cursor_telemetry: bool,
    pub prefer_hardware_encoder: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingSessionResult {
    pub video_path: PathBuf,
    pub system_audio_path: Option<PathBuf>,
    pub microphone_audio_path: Option<PathBuf>,
    pub cursor_telemetry_path: Option<PathBuf>,
    pub duration_ms: f64,
    pub width: u32,
    pub height: u32,
    pub dropped_frames: u64,
}

/// Live atomic metrics shared lock-free with the egui Recording HUD.
#[derive(Debug, Default)]
pub struct CaptureLiveMetrics {
    pub is_recording: AtomicBool,
    pub is_paused: AtomicBool,
    /// Fixed-point 0..1000 RMS level for live microphone/system audio meter.
    pub audio_level_milli: AtomicU32,
    pub encoded_frames: AtomicU32,
}

/// Enumerates all capturable Windows displays and non-cloaked visible windows.
pub fn enumerate_capture_sources() -> Vec<CaptureSource> {
    #[cfg(target_os = "windows")]
    {
        sources::enumerate_all_sources()
    }
    #[cfg(not(target_os = "windows"))]
    {
        vec![CaptureSource {
            id: "display-0".to_string(),
            name: "Primary Display (1920x1080)".to_string(),
            bounds: CaptureRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            kind: CaptureSourceKind::Display {
                monitor_handle: 0,
                is_primary: true,
            },
        }]
    }
}

/// Detects whether Windows 10 is currently using Light or Dark app theme via registry.
pub fn detect_windows_dark_mode() -> bool {
    #[cfg(target_os = "windows")]
    {
        sources::is_windows_dark_theme()
    }
    #[cfg(not(target_os = "windows"))]
    {
        true
    }
}

/// Reads the user's current Windows desktop wallpaper path for Scene background matching.
pub fn get_windows_desktop_wallpaper() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        sources::desktop_wallpaper_path()
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Orchestrates video (WGC + Media Foundation), audio (WASAPI), and cursor telemetry threads.
pub struct CaptureController {
    pub metrics: Arc<CaptureLiveMetrics>,
    started_at: Option<Instant>,
    paused_accum_ms: f64,
    pause_started_at: Option<Instant>,
    #[cfg(target_os = "windows")]
    active_session: Option<WindowsActiveSession>,
}

#[cfg(target_os = "windows")]
struct WindowsActiveSession {
    stop_flag: Arc<AtomicBool>,
    video_path: PathBuf,
    system_audio_path: Option<PathBuf>,
    mic_audio_path: Option<PathBuf>,
    cursor_path: Option<PathBuf>,
    width: u32,
    height: u32,
    video_handle: Option<std::thread::JoinHandle<Result<u64, CaptureError>>>,
    sys_audio_handle: Option<std::thread::JoinHandle<Result<(), CaptureError>>>,
    mic_audio_handle: Option<std::thread::JoinHandle<Result<(), CaptureError>>>,
    cursor_handle: Option<std::thread::JoinHandle<Result<(), CaptureError>>>,
}

impl Default for CaptureController {
    fn default() -> Self {
        Self::new()
    }
}

impl CaptureController {
    pub fn new() -> Self {
        Self {
            metrics: Arc::new(CaptureLiveMetrics::default()),
            started_at: None,
            paused_accum_ms: 0.0,
            pause_started_at: None,
            #[cfg(target_os = "windows")]
            active_session: None,
        }
    }

    pub fn elapsed_recording_ms(&self) -> f64 {
        let Some(start) = self.started_at else {
            return 0.0;
        };
        let total = start.elapsed().as_secs_f64() * 1000.0;
        let current_pause = self
            .pause_started_at
            .map(|p| p.elapsed().as_secs_f64() * 1000.0)
            .unwrap_or(0.0);
        (total - self.paused_accum_ms - current_pause).max(0.0)
    }

    pub fn set_paused(&mut self, paused: bool) {
        let was_paused = self.metrics.is_paused.swap(paused, Ordering::SeqCst);
        if paused && !was_paused {
            self.pause_started_at = Some(Instant::now());
        } else if !paused && was_paused {
            if let Some(p) = self.pause_started_at.take() {
                self.paused_accum_ms += p.elapsed().as_secs_f64() * 1000.0;
            }
        }
    }

    pub fn start(&mut self, config: RecordingSessionConfig) -> Result<(), CaptureError> {
        if self.metrics.is_recording.load(Ordering::SeqCst) {
            return Err(CaptureError::AlreadyRecording);
        }
        std::fs::create_dir_all(&config.output_dir)?;

        #[cfg(target_os = "windows")]
        {
            let stamp = chrono::Local::now().format("RecoRA_%Y%m%d_%H%M%S");
            let video_path = config.output_dir.join(format!("{stamp}.mp4"));
            let sys_audio_path = if config.capture_system_audio {
                Some(config.output_dir.join(format!("{stamp}.system.wav")))
            } else {
                None
            };
            let mic_audio_path = if config.capture_microphone {
                Some(config.output_dir.join(format!("{stamp}.mic.wav")))
            } else {
                None
            };
            let cursor_path = if config.record_cursor_telemetry {
                Some(config.output_dir.join(format!("{stamp}.cursor.json")))
            } else {
                None
            };

            let stop_flag = Arc::new(AtomicBool::new(false));
            let metrics = Arc::clone(&self.metrics);
            metrics.is_recording.store(true, Ordering::SeqCst);
            metrics.is_paused.store(false, Ordering::SeqCst);
            metrics.encoded_frames.store(0, Ordering::SeqCst);

            let width = (config.source.bounds.width & !1).max(2);
            let height = (config.source.bounds.height & !1).max(2);

            let v_stop = Arc::clone(&stop_flag);
            let v_metrics = Arc::clone(&metrics);
            let v_path = video_path.clone();
            let v_source = config.source.clone();
            let v_fps = config.fps.clamp(15, 120);
            let hw = config.prefer_hardware_encoder;
            let video_handle = std::thread::Builder::new()
                .name("recora-wgc-video".into())
                .spawn(move || wgc::run_wgc_capture_loop(v_source, v_path, v_fps, hw, v_stop, v_metrics))?;

            let sys_audio_handle = if let Some(ref path) = sys_audio_path {
                let a_stop = Arc::clone(&stop_flag);
                let a_metrics = Arc::clone(&metrics);
                let a_path = path.clone();
                Some(
                    std::thread::Builder::new()
                        .name("recora-wasapi-loopback".into())
                        .spawn(move || wasapi::run_wasapi_capture(true, a_path, a_stop, a_metrics))?,
                )
            } else {
                None
            };

            let mic_audio_handle = if let Some(ref path) = mic_audio_path {
                let m_stop = Arc::clone(&stop_flag);
                let m_metrics = Arc::clone(&metrics);
                let m_path = path.clone();
                Some(
                    std::thread::Builder::new()
                        .name("recora-wasapi-mic".into())
                        .spawn(move || wasapi::run_wasapi_capture(false, m_path, m_stop, m_metrics))?,
                )
            } else {
                None
            };

            let cursor_handle = if let Some(ref path) = cursor_path {
                let c_stop = Arc::clone(&stop_flag);
                let c_metrics = Arc::clone(&metrics);
                let c_path = path.clone();
                let bounds = config.source.bounds;
                Some(
                    std::thread::Builder::new()
                        .name("recora-cursor-monitor".into())
                        .spawn(move || cursor_monitor::run_cursor_monitor(bounds, c_path, c_stop, c_metrics))?,
                )
            } else {
                None
            };

            self.started_at = Some(Instant::now());
            self.paused_accum_ms = 0.0;
            self.pause_started_at = None;
            self.active_session = Some(WindowsActiveSession {
                stop_flag,
                video_path,
                system_audio_path: sys_audio_path,
                mic_audio_path,
                cursor_path,
                width,
                height,
                video_handle: Some(video_handle),
                sys_audio_handle,
                mic_audio_handle,
                cursor_handle,
            });
            Ok(())
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = config;
            Err(CaptureError::UnsupportedPlatform)
        }
    }

    pub fn stop(&mut self) -> Result<RecordingSessionResult, CaptureError> {
        #[cfg(target_os = "windows")]
        {
            let mut session = self
                .active_session
                .take()
                .ok_or(CaptureError::NotRecording)?;
            let duration_ms = self.elapsed_recording_ms();
            session.stop_flag.store(true, Ordering::SeqCst);
            self.metrics.is_recording.store(false, Ordering::SeqCst);
            self.metrics.is_paused.store(false, Ordering::SeqCst);
            self.started_at = None;

            let mut dropped_frames = 0_u64;
            if let Some(h) = session.video_handle.take() {
                if let Ok(Ok(dropped)) = h.join() {
                    dropped_frames = dropped;
                }
            }
            if let Some(h) = session.sys_audio_handle.take() {
                let _ = h.join();
            }
            if let Some(h) = session.mic_audio_handle.take() {
                let _ = h.join();
            }
            if let Some(h) = session.cursor_handle.take() {
                let _ = h.join();
            }

            Ok(RecordingSessionResult {
                video_path: session.video_path,
                system_audio_path: session.system_audio_path.filter(|p| p.exists()),
                microphone_audio_path: session.mic_audio_path.filter(|p| p.exists()),
                cursor_telemetry_path: session.cursor_path.filter(|p| p.exists()),
                duration_ms,
                width: session.width,
                height: session.height,
                dropped_frames,
            })
        }

        #[cfg(not(target_os = "windows"))]
        {
            Err(CaptureError::UnsupportedPlatform)
        }
    }
}
