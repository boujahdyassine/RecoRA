//! Central application state for RecoRA connecting capture, timeline, project I/O, export, and UI.

use crate::theme::{apply_theme, StudioPalette};
use crate::ui;
use recora_capture::{CaptureController, CaptureSource, RecordingSessionConfig};
use recora_core::{
    AppSettings, CursorVisualType, EditorHistory, EditorProjectData, RecordingLibrary,
    ShortcutsConfig, ZoomDepth, ZoomFocus, ZoomRegion,
};
use recora_export::{
    ExportFormat, ExportJobConfig, ExportProgress, ExportQuality, ModelDownloadProgress,
};
use recora_timeline::{
    CursorClickEvent, CursorTelemetry, CursorTelemetrySample, MouseButton, TimelineProjection,
};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveWorkspace {
    Studio,
    Recorder,
    Library,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Scene,
    Cursor,
    Zoom,
    Webcam,
    Annotations,
    Captions,
    Audio,
    Crop,
}

pub struct RecoRaApp {
    pub workspace: ActiveWorkspace,
    pub inspector_tab: InspectorTab,
    pub settings: AppSettings,
    pub shortcuts: ShortcutsConfig,
    pub library: RecordingLibrary,
    pub library_search: String,

    // Active project & timeline state
    pub project: EditorProjectData,
    pub project_path: Option<PathBuf>,
    pub history: EditorHistory,
    pub cursor_telemetry: CursorTelemetry,
    pub source_duration_ms: f64,
    pub playhead_ms: f64,
    pub is_playing: bool,
    pub last_frame_instant: Instant,
    pub timeline_zoom: f32,
    pub selected_zoom_id: Option<String>,
    pub selected_annotation_id: Option<String>,
    pub selected_caption_id: Option<String>,

    // Screen capture state
    pub capture: CaptureController,
    pub available_sources: Vec<CaptureSource>,
    pub selected_source_idx: usize,

    // Export modal & worker state
    pub show_export_modal: bool,
    pub export_format: ExportFormat,
    pub export_quality: ExportQuality,
    pub export_width: u32,
    pub export_height: u32,
    pub export_fps: u32,
    pub export_srt: bool,
    pub export_vtt: bool,
    pub export_progress: Option<Arc<ExportProgress>>,
    pub export_status_message: Arc<Mutex<Option<String>>>,

    // Auto-caption Whisper download state
    pub model_download_progress: Option<Arc<ModelDownloadProgress>>,
    pub model_download_status: Arc<Mutex<Option<String>>>,

    // Settings dialog & status toast
    pub show_settings_modal: bool,
    pub status_banner: Option<(String, Instant)>,
    pub palette: StudioPalette,
}

impl RecoRaApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let settings = AppSettings::load();
        let palette = apply_theme(&cc.egui_ctx, settings.theme);
        let available_sources = recora_capture::enumerate_capture_sources();
        let library = RecordingLibrary::scan_directory(&settings.recording.default_recordings_dir);

        // Seed an immediate interactive starter project so the Studio is immediately testable
        let mut project = EditorProjectData::new("demo_recording.mp4", 16_000.0);
        project.editor.zoom_regions.push(ZoomRegion {
            id: "zoom-1".into(),
            start_ms: 2500.0,
            end_ms: 6800.0,
            depth: ZoomDepth::D3,
            focus: ZoomFocus { cx: 0.62, cy: 0.42 },
            follow_cursor: false,
            easing: None,
        });

        let cursor_telemetry = build_demo_cursor_telemetry(16_000.0);

        Self {
            workspace: ActiveWorkspace::Studio,
            inspector_tab: InspectorTab::Scene,
            settings,
            shortcuts: ShortcutsConfig::default(),
            library,
            library_search: String::new(),
            project,
            project_path: None,
            history: EditorHistory::default(),
            cursor_telemetry,
            source_duration_ms: 16_000.0,
            playhead_ms: 3600.0,
            is_playing: false,
            last_frame_instant: Instant::now(),
            timeline_zoom: 1.0,
            selected_zoom_id: Some("zoom-1".into()),
            selected_annotation_id: None,
            selected_caption_id: None,
            capture: CaptureController::new(),
            available_sources,
            selected_source_idx: 0,
            show_export_modal: false,
            export_format: ExportFormat::Mp4,
            export_quality: ExportQuality::High,
            export_width: 1920,
            export_height: 1080,
            export_fps: 60,
            export_srt: true,
            export_vtt: false,
            export_progress: None,
            export_status_message: Arc::new(Mutex::new(None)),
            model_download_progress: None,
            model_download_status: Arc::new(Mutex::new(None)),
            show_settings_modal: false,
            status_banner: None,
            palette,
        }
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_banner = Some((msg.into(), Instant::now()));
    }

    pub fn push_undo_snapshot(&mut self) {
        self.history.push(self.project.editor.clone());
    }

    pub fn undo(&mut self) {
        if let Some(prev) = self.history.undo(self.project.editor.clone()) {
            self.project.editor = prev;
            self.set_status("Undid last change");
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.history.redo(self.project.editor.clone()) {
            self.project.editor = next;
            self.set_status("Redid change");
        }
    }

    pub fn projection(&self) -> TimelineProjection {
        TimelineProjection::from_clips(&self.project.editor.clip_regions, self.source_duration_ms)
    }

    pub fn start_recording(&mut self) {
        let Some(source) = self.available_sources.get(self.selected_source_idx).cloned() else {
            self.set_status("No capture source selected");
            return;
        };
        let cfg = RecordingSessionConfig {
            source,
            output_dir: self.settings.recording.default_recordings_dir.clone(),
            fps: self.settings.recording.fps,
            capture_system_audio: self.settings.recording.capture_system_audio,
            capture_microphone: self.settings.recording.capture_microphone,
            microphone_device_id: self.settings.recording.selected_microphone_id.clone(),
            record_cursor_telemetry: self.settings.recording.record_cursor_telemetry,
            prefer_hardware_encoder: self.settings.recording.prefer_hardware_encoder,
        };
        match self.capture.start(cfg) {
            Ok(()) => self.set_status("Recording started via Windows Graphics Capture"),
            Err(err) => self.set_status(format!("Capture start error: {err}")),
        }
    }

    pub fn stop_recording_and_open_editor(&mut self) {
        match self.capture.stop() {
            Ok(result) => {
                let dur = result.duration_ms.max(1000.0);
                self.source_duration_ms = dur;
                self.project = EditorProjectData::new(
                    result.video_path.to_string_lossy().to_string(),
                    dur,
                );
                self.project_path = None;
                self.history.clear();
                self.playhead_ms = 0.0;
                if let Some(ref cur_path) = result.cursor_telemetry_path {
                    if let Ok(t) = CursorTelemetry::load_from_path(cur_path) {
                        self.cursor_telemetry = t;
                    }
                }
                self.library = RecordingLibrary::scan_directory(
                    &self.settings.recording.default_recordings_dir,
                );
                self.workspace = ActiveWorkspace::Studio;
                self.set_status(format!(
                    "Saved recording ({:.1}s, {} dropped frames)",
                    dur / 1000.0,
                    result.dropped_frames
                ));
            }
            Err(err) => self.set_status(format!("Failed to stop recording: {err}")),
        }
    }

    pub fn open_project_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Recordly / RecoRA Project", &["recordly", "recora"])
            .add_filter("Video Files", &["mp4", "webm", "mov", "mkv"])
            .pick_file()
        {
            self.load_path(path);
        }
    }

    pub fn load_path(&mut self, path: PathBuf) {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        if ext == "recordly" || ext == "recora" {
            match EditorProjectData::load_from_path(&path, None) {
                Ok(proj) => {
                    let max_clip = proj
                        .editor
                        .clip_regions
                        .iter()
                        .map(|c| c.end_ms)
                        .fold(0.0_f64, f64::max);
                    self.source_duration_ms = max_clip.max(10_000.0);
                    self.project = proj;
                    self.project_path = Some(path.clone());
                    self.settings.record_recent_project(path.clone());
                    let _ = self.settings.save();
                    self.history.clear();
                    self.playhead_ms = 0.0;
                    self.workspace = ActiveWorkspace::Studio;
                    self.set_status(format!("Opened project {}", path.display()));
                }
                Err(err) => self.set_status(format!("Failed to open project: {err}")),
            }
        } else {
            self.source_duration_ms = 15_000.0;
            self.project =
                EditorProjectData::new(path.to_string_lossy().to_string(), self.source_duration_ms);
            self.project_path = None;
            self.history.clear();
            self.playhead_ms = 0.0;
            self.workspace = ActiveWorkspace::Studio;
            self.set_status(format!("Loaded video {}", path.display()));
        }
    }

    pub fn save_project(&mut self, save_as: bool) {
        let target = if save_as || self.project_path.is_none() {
            rfd::FileDialog::new()
                .add_filter("Recordly Project (.recordly)", &["recordly"])
                .set_file_name("untitled.recordly")
                .save_file()
        } else {
            self.project_path.clone()
        };

        if let Some(path) = target {
            match self.project.save_to_path(&path, self.source_duration_ms) {
                Ok(()) => {
                    self.project_path = Some(path.clone());
                    self.settings.record_recent_project(path.clone());
                    let _ = self.settings.save();
                    self.set_status(format!("Saved {}", path.display()));
                }
                Err(err) => self.set_status(format!("Save failed: {err}")),
            }
        }
    }

    pub fn launch_export(&mut self) {
        let ext = match self.export_format {
            ExportFormat::Mp4 => "mp4",
            ExportFormat::Gif => "gif",
        };
        let Some(output_path) = rfd::FileDialog::new()
            .add_filter(ext.to_uppercase(), &[ext])
            .set_file_name(format!("RecoRA_export.{ext}"))
            .save_file()
        else {
            return;
        };

        let cfg = ExportJobConfig {
            source_video: PathBuf::from(&self.project.video_path),
            extra_audio_tracks: self
                .project
                .editor
                .audio_regions
                .iter()
                .map(|a| PathBuf::from(&a.audio_path))
                .collect(),
            output_path,
            format: self.export_format,
            quality: self.export_quality,
            width: self.export_width,
            height: self.export_height,
            fps: self.export_fps,
            export_srt_sidecar: self.export_srt,
            export_vtt_sidecar: self.export_vtt,
            custom_ffmpeg_path: self.settings.custom_ffmpeg_path.clone(),
        };

        let progress = Arc::new(ExportProgress::default());
        let progress_clone = Arc::clone(&progress);
        let editor_clone = self.project.editor.clone();
        let status_slot = Arc::clone(&self.export_status_message);
        if let Ok(mut s) = status_slot.lock() {
            *s = Some("Exporting...".to_string());
        }
        self.export_progress = Some(progress);

        std::thread::spawn(move || {
            let outcome = recora_export::run_export_job(&cfg, &editor_clone, progress_clone);
            if let Ok(mut s) = status_slot.lock() {
                *s = Some(match outcome {
                    Ok(res) => format!(
                        "Export complete: {} ({:.2} MB)",
                        res.output_path.display(),
                        res.output_bytes as f64 / (1024.0 * 1024.0)
                    ),
                    Err(err) => format!("Export error: {err}"),
                });
            }
        });
    }
}

impl eframe::App for RecoRaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.palette = apply_theme(ctx, self.settings.theme);

        // Advance playback clock smoothly
        let now = Instant::now();
        let dt_ms = (now - self.last_frame_instant).as_secs_f64() * 1000.0;
        self.last_frame_instant = now;

        if self.is_playing {
            let total = self.projection().total_output_duration_ms.max(1000.0);
            self.playhead_ms += dt_ms;
            if self.playhead_ms >= total {
                self.playhead_ms = 0.0;
            }
            ctx.request_repaint();
        } else if self.capture.metrics.is_recording.load(Ordering::Relaxed)
            || self.export_progress.is_some()
            || self.model_download_progress.is_some()
        {
            ctx.request_repaint();
        }

        // Handle core editor keyboard shortcuts (read input state first, act after lock releases)
        if !ctx.wants_keyboard_input() {
            let (toggle_play, do_undo, do_redo, do_save, do_export) = ctx.input(|i| {
                let space = i.key_pressed(egui::Key::Space);
                let z = i.modifiers.command && i.key_pressed(egui::Key::Z);
                let undo = z && !i.modifiers.shift;
                let redo = z && i.modifiers.shift;
                let save = i.modifiers.command && i.key_pressed(egui::Key::S);
                let export = i.modifiers.command && i.key_pressed(egui::Key::E);
                (space, undo, redo, save, export)
            });
            if toggle_play {
                self.is_playing = !self.is_playing;
            }
            if do_undo {
                self.undo();
            }
            if do_redo {
                self.redo();
            }
            if do_save {
                self.save_project(false);
            }
            if do_export {
                self.show_export_modal = true;
            }
        }

        ui::header::show_header(self, ctx);

        match self.workspace {
            ActiveWorkspace::Studio => {
                ui::timeline::show_timeline(self, ctx);
                ui::inspector::show_inspector(self, ctx);
                ui::preview::show_preview_viewport(self, ctx);
            }
            ActiveWorkspace::Recorder => {
                ui::recorder_hud::show_recorder_workspace(self, ctx);
            }
            ActiveWorkspace::Library => {
                ui::library::show_library_workspace(self, ctx);
            }
        }

        if self.show_export_modal {
            ui::export_modal::show_export_modal(self, ctx);
        }
    }
}

fn build_demo_cursor_telemetry(duration_ms: f64) -> CursorTelemetry {
    let mut samples = Vec::new();
    let steps = 120;
    for i in 0..=steps {
        let t = (i as f64 / steps as f64) * duration_ms;
        let p = (i as f32 / steps as f32) * std::f32::consts::TAU;
        samples.push(CursorTelemetrySample {
            time_ms: t,
            x: 0.5 + 0.24 * p.cos(),
            y: 0.48 + 0.16 * (p * 1.5).sin(),
            shape: if i > 30 && i < 65 {
                CursorVisualType::Pointer
            } else {
                CursorVisualType::Arrow
            },
            visible: true,
        });
    }
    CursorTelemetry {
        samples,
        clicks: vec![
            CursorClickEvent {
                time_ms: 3200.0,
                x: 0.62,
                y: 0.42,
                button: MouseButton::Left,
            },
            CursorClickEvent {
                time_ms: 9100.0,
                x: 0.34,
                y: 0.55,
                button: MouseButton::Left,
            },
        ],
    }
}
