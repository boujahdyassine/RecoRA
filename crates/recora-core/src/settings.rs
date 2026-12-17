//! Application preferences, theme settings, and Windows AppData path management.

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    Light,
    Dark,
    System,
}

impl Default for ThemePreference {
    fn default() -> Self {
        Self::System
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingPreferences {
    pub fps: u32,
    pub capture_system_audio: bool,
    pub capture_microphone: bool,
    pub selected_microphone_id: Option<String>,
    pub capture_webcam: bool,
    pub selected_webcam_id: Option<String>,
    pub countdown_seconds: u32,
    pub hide_hud_from_capture: bool,
    pub record_cursor_telemetry: bool,
    pub prefer_hardware_encoder: bool,
    pub default_recordings_dir: PathBuf,
}

impl Default for RecordingPreferences {
    fn default() -> Self {
        Self {
            fps: 60,
            capture_system_audio: true,
            capture_microphone: false,
            selected_microphone_id: None,
            capture_webcam: false,
            selected_webcam_id: None,
            countdown_seconds: 3,
            hide_hud_from_capture: true,
            record_cursor_telemetry: true,
            prefer_hardware_encoder: true,
            default_recordings_dir: default_recordings_directory(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: ThemePreference,
    pub recording: RecordingPreferences,
    pub autosave_interval_secs: u64,
    pub custom_ffmpeg_path: Option<PathBuf>,
    pub recent_projects: Vec<PathBuf>,
    pub whisper_models_dir: PathBuf,
    #[serde(default)]
    pub custom_wallpapers: Vec<PathBuf>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            recording: RecordingPreferences::default(),
            autosave_interval_secs: 30,
            custom_ffmpeg_path: None,
            recent_projects: Vec::new(),
            whisper_models_dir: app_data_dir().join("models"),
            custom_wallpapers: Vec::new(),
        }
    }
}

impl AppSettings {
    pub fn settings_path() -> PathBuf {
        app_data_dir().join("settings.json")
    }

    pub fn load() -> Self {
        let path = Self::settings_path();
        fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::settings_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }

    pub fn record_recent_project(&mut self, path: PathBuf) {
        self.recent_projects.retain(|p| p != &path);
        self.recent_projects.insert(0, path);
        self.recent_projects.truncate(20);
    }

    pub fn add_custom_wallpaper(&mut self, path: PathBuf) {
        self.custom_wallpapers.retain(|p| p != &path);
        self.custom_wallpapers.insert(0, path);
        self.custom_wallpapers.truncate(24);
    }

    pub fn remove_custom_wallpaper(&mut self, path: &std::path::Path) {
        self.custom_wallpapers.retain(|p| p.as_path() != path);
    }
}

pub fn app_data_dir() -> PathBuf {
    ProjectDirs::from("org", "RecoRA", "RecoRA")
        .map(|d| d.data_local_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".recora"))
}

pub fn default_recordings_directory() -> PathBuf {
    directories::UserDirs::new()
        .and_then(|u| u.video_dir().map(|v| v.join("RecoRA")))
        .unwrap_or_else(|| app_data_dir().join("Recordings"))
}
