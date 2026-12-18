//! Central application state for RecoRA connecting capture, live Media Foundation
//! video preview decoding, custom user wallpaper textures, timeline projection,
//! countdown recording, project I/O, composited export, and UI.

use crate::theme::{apply_theme, StudioPalette};
use crate::ui;
use recora_capture::{
    CaptureController, CaptureSource, PreviewVideoPlayer, RecordingSessionConfig,
};
use recora_core::{
    AppSettings, CursorVisualType, EditorHistory, EditorProjectData, RecordingLibrary,
    ShortcutsConfig, ZoomDepth, ZoomFocus, ZoomRegion,
};
use recora_export::{
    resolve_export_dimensions, ExportFormat, ExportJobConfig, ExportProgress, ExportQuality,
    FfmpegSidecar, ModelDownloadProgress,
};
use recora_timeline::{
    split_clip_at, CursorClickEvent, CursorTelemetry, CursorTelemetrySample, MouseButton,
    TimelineProjection,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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

    // Live Media Foundation video decoder & GPU preview texture
    pub video_player: PreviewVideoPlayer,
    pub preview_texture: Option<egui::TextureHandle>,
    pub last_uploaded_frame_gen: u64,
    pub video_dimensions: (u32, u32),

    // Custom user wallpaper GPU texture cache
    pub wallpaper_texture: Option<egui::TextureHandle>,
    pub wallpaper_tex_dimensions: (u32, u32),
    pub loaded_wallpaper_key: String,

    // Screen capture & countdown state
    pub capture: CaptureController,
    pub available_sources: Vec<CaptureSource>,
    pub selected_source_idx: usize,
    pub countdown_deadline: Option<Instant>,

    // Export modal & worker state
    pub show_export_modal: bool,
    pub ffmpeg_detected: bool,
    pub export_format: ExportFormat,
    pub export_quality: ExportQuality,
    pub export_width: u32,
    pub export_height: u32,
    pub export_fps: u32,
    pub export_srt: bool,
    pub export_vtt: bool,
    pub export_progress: Option<Arc<ExportProgress>>,
    pub export_status_message: Arc<Mutex<Option<String>>>,
    pub last_export_output_path: Arc<Mutex<Option<PathBuf>>>,

    // Auto-caption Whisper download state
    pub model_download_progress: Option<Arc<ModelDownloadProgress>>,
    pub model_download_status: Arc<Mutex<Option<String>>>,

    // Status toast & resolved theme palette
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
        let ffmpeg_detected = FfmpegSidecar::discover(settings.custom_ffmpeg_path.as_deref()).is_ok();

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
            video_player: PreviewVideoPlayer::new(),
            preview_texture: None,
            last_uploaded_frame_gen: 0,
            video_dimensions: (1920, 1080),
            wallpaper_texture: None,
            wallpaper_tex_dimensions: (1, 1),
            loaded_wallpaper_key: String::new(),
            capture: CaptureController::new(),
            available_sources,
            selected_source_idx: 0,
            countdown_deadline: None,
            show_export_modal: false,
            ffmpeg_detected,
            export_format: ExportFormat::Mp4,
            export_quality: ExportQuality::High,
            export_width: 1920,
            export_height: 1080,
            export_fps: 60,
            export_srt: true,
            export_vtt: false,
            export_progress: None,
            export_status_message: Arc::new(Mutex::new(None)),
            last_export_output_path: Arc::new(Mutex::new(None)),
            model_download_progress: None,
            model_download_status: Arc::new(Mutex::new(None)),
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

    pub fn is_export_running(&self) -> bool {
        self.export_progress
            .as_ref()
            .is_some_and(|p| !p.finished.load(Ordering::Relaxed))
    }

    pub fn refresh_ffmpeg_status(&mut self) {
        self.ffmpeg_detected =
            FfmpegSidecar::discover(self.settings.custom_ffmpeg_path.as_deref()).is_ok();
    }

    pub fn open_current_video_in_player(&mut self) {
        self.preview_texture = None;
        self.last_uploaded_frame_gen = 0;
        let path = PathBuf::from(&self.project.video_path);
        if path.exists() {
            self.video_player.open_path(&path);
            self.video_player.request_time_ms(0.0);
        } else {
            self.video_player.close();
        }
    }

    pub fn browse_custom_wallpaper(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])
            .pick_file()
        {
            self.push_undo_snapshot();
            self.project.editor.wallpaper = path.to_string_lossy().to_string();
            self.settings.add_custom_wallpaper(path.clone());
            let _ = self.settings.save();
            self.loaded_wallpaper_key.clear();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("wallpaper");
            self.set_status(format!("Applied custom wallpaper: {name}"));
        }
    }

    pub fn request_start_recording(&mut self) {
        let secs = self.settings.recording.countdown_seconds;
        if secs > 0 {
            self.countdown_deadline = Some(Instant::now() + Duration::from_secs(secs as u64));
            self.set_status(format!("Recording starts in {secs}s..."));
        } else {
            self.start_recording();
        }
    }

    pub fn cancel_countdown(&mut self) {
        self.countdown_deadline = None;
        self.set_status("Recording countdown cancelled");
    }

    pub fn start_recording(&mut self) {
        self.countdown_deadline = None;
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
            Ok(()) => self.set_status("Recording active (Windows Graphics Capture)"),
            Err(err) => self.set_status(format!("Capture start error: {err}")),
        }
    }

    pub fn stop_recording_and_open_editor(&mut self) {
        self.countdown_deadline = None;
        match self.capture.stop() {
            Ok(result) => {
                let dur = result.duration_ms.max(1000.0);
                let prev_wallpaper = self.project.editor.wallpaper.clone();
                self.source_duration_ms = dur;
                self.project = EditorProjectData::new(
                    result.video_path.to_string_lossy().to_string(),
                    dur,
                );
                // Preserve the user's chosen wallpaper across fresh recordings
                if !prev_wallpaper.is_empty() {
                    self.project.editor.wallpaper = prev_wallpaper;
                }
                self.project_path = None;
                self.history.clear();
                self.playhead_ms = 0.0;
                self.is_playing = false;
                self.selected_zoom_id = None;
                if let Some(ref cur_path) = result.cursor_telemetry_path {
                    if let Ok(t) = CursorTelemetry::load_from_path(cur_path) {
                        self.cursor_telemetry = t;
                    }
                } else {
                    self.cursor_telemetry = CursorTelemetry::default();
                }
                self.open_current_video_in_player();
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
                    self.is_playing = false;
                    self.loaded_wallpaper_key.clear();
                    let cur_sidecar = PathBuf::from(&self.project.video_path)
                        .with_extension("cursor.json");
                    if let Ok(t) = CursorTelemetry::load_from_path(&cur_sidecar) {
                        self.cursor_telemetry = t;
                    }
                    self.open_current_video_in_player();
                    self.workspace = ActiveWorkspace::Studio;
                    self.set_status(format!("Opened project {}", path.display()));
                }
                Err(err) => self.set_status(format!("Failed to open project: {err}")),
            }
        } else {
            let prev_wallpaper = self.project.editor.wallpaper.clone();
            self.source_duration_ms = 15_000.0;
            self.project =
                EditorProjectData::new(path.to_string_lossy().to_string(), self.source_duration_ms);
            if !prev_wallpaper.is_empty() {
                self.project.editor.wallpaper = prev_wallpaper;
            }
            self.project_path = None;
            self.history.clear();
            self.playhead_ms = 0.0;
            self.is_playing = false;
            let cur_sidecar = path.with_extension("cursor.json");
            if let Ok(t) = CursorTelemetry::load_from_path(&cur_sidecar) {
                self.cursor_telemetry = t;
            } else {
                self.cursor_telemetry = CursorTelemetry::default();
            }
            self.open_current_video_in_player();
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

    pub fn browse_custom_ffmpeg(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("FFmpeg Executable", &["exe"])
            .pick_file()
        {
            self.settings.custom_ffmpeg_path = Some(path.clone());
            let _ = self.settings.save();
            self.refresh_ffmpeg_status();
            self.set_status(format!("FFmpeg configured: {}", path.display()));
        }
    }

    pub fn launch_export(&mut self) {
        if self.is_export_running() {
            return;
        }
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

        let (src_w, src_h) = self.video_dimensions;
        let (out_w, out_h) = resolve_export_dimensions(
            self.export_height,
            self.project.editor.aspect_ratio,
            src_w,
            src_h,
        );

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
            width: out_w,
            height: out_h,
            fps: self.export_fps,
            export_srt_sidecar: self.export_srt,
            export_vtt_sidecar: self.export_vtt,
            custom_ffmpeg_path: self.settings.custom_ffmpeg_path.clone(),
        };

        let progress = Arc::new(ExportProgress::default());
        let progress_clone = Arc::clone(&progress);
        let editor_clone = self.project.editor.clone();
        let cursor_clone = self.cursor_telemetry.clone();
        let duration_ms = self.source_duration_ms;
        let status_slot = Arc::clone(&self.export_status_message);
        let out_path_slot = Arc::clone(&self.last_export_output_path);
        if let Ok(mut s) = status_slot.lock() {
            *s = Some(format!("Compositing and encoding {out_w}x{out_h} frames..."));
        }
        if let Ok(mut p) = out_path_slot.lock() {
            *p = None;
        }
        self.export_progress = Some(progress);

        std::thread::spawn(move || {
            let outcome = recora_export::run_export_job(
                &cfg,
                &editor_clone,
                &cursor_clone,
                duration_ms,
                progress_clone,
            );
            if let Ok(mut s) = status_slot.lock() {
                *s = Some(match outcome {
                    Ok(res) => {
                        if let Ok(mut p) = out_path_slot.lock() {
                            *p = Some(res.output_path.clone());
                        }
                        let mb = res.output_bytes as f64 / (1024.0 * 1024.0);
                        match res.note {
                            Some(note) => format!(
                                "Export complete: {} ({mb:.2} MB) — {note}",
                                res.output_path.display()
                            ),
                            None => format!(
                                "Export complete: {} ({mb:.2} MB)",
                                res.output_path.display()
                            ),
                        }
                    }
                    Err(err) => format!("Export failed: {err}"),
                });
            }
        });
    }

    pub fn sync_wallpaper_texture(&mut self, ctx: &egui::Context) {
        let wp = self.project.editor.wallpaper.trim();
        let blur_bucket = (self.project.editor.background_blur.clamp(0.0, 1.0) * 10.0).round() as u32;
        let key = format!("{wp}|{blur_bucket}");
        if self.loaded_wallpaper_key == key {
            return;
        }
        self.loaded_wallpaper_key = key;

        if wp.is_empty() || wp.starts_with('#') || wp.starts_with("gradient:") {
            self.wallpaper_texture = None;
            return;
        }

        let path = Path::new(wp);
        if !path.is_file() {
            self.wallpaper_texture = None;
            return;
        }

        match image::open(path) {
            Ok(dyn_img) => {
                // Downscale very large 4K+ wallpapers to <= 1600px wide for instant preview & low RAM
                let mut rgba = if dyn_img.width() > 1600 || dyn_img.height() > 1600 {
                    dyn_img
                        .resize(1600, 1600, image::imageops::FilterType::Triangle)
                        .to_rgba8()
                } else {
                    dyn_img.to_rgba8()
                };
                if blur_bucket > 0 {
                    let sigma = (blur_bucket as f32 / 10.0) * 14.0;
                    rgba = image::imageops::blur(&rgba, sigma.max(0.5));
                }
                let (w, h) = rgba.dimensions();
                self.wallpaper_tex_dimensions = (w.max(1), h.max(1));
                let color_img = egui::ColorImage::from_rgba_unmultiplied(
                    [w as usize, h as usize],
                    rgba.as_raw(),
                );
                self.wallpaper_texture = Some(ctx.load_texture(
                    "recora_custom_wallpaper",
                    color_img,
                    egui::TextureOptions::LINEAR,
                ));
            }
            Err(err) => {
                self.wallpaper_texture = None;
                self.set_status(format!("Could not decode wallpaper image: {err}"));
            }
        }
    }

    fn poll_video_preview_texture(&mut self, ctx: &egui::Context, source_ms: f64) {
        self.video_player.request_time_ms(source_ms);

        if let Some(frame) = self.video_player.latest_frame() {
            if frame.generation != self.last_uploaded_frame_gen
                && frame.width > 0
                && frame.height > 0
                && frame.rgba.len() == (frame.width as usize) * (frame.height as usize) * 4
            {
                self.last_uploaded_frame_gen = frame.generation;
                self.video_dimensions = (frame.width, frame.height);

                // Sync real probed video duration if clip list is still default single-clip
                if frame.duration_ms > 200.0
                    && (self.source_duration_ms - frame.duration_ms).abs() > 250.0
                {
                    let old_dur = self.source_duration_ms;
                    self.source_duration_ms = frame.duration_ms;
                    if self.project.editor.clip_regions.len() == 1
                        && (self.project.editor.clip_regions[0].end_ms - old_dur).abs() < 500.0
                    {
                        self.project.editor.clip_regions[0].end_ms = frame.duration_ms;
                    }
                }

                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [frame.width as usize, frame.height as usize],
                    &frame.rgba,
                );
                if let Some(ref mut tex) = self.preview_texture {
                    tex.set(image, egui::TextureOptions::LINEAR);
                } else {
                    self.preview_texture = Some(ctx.load_texture(
                        "recora_video_preview",
                        image,
                        egui::TextureOptions::LINEAR,
                    ));
                }
            }
        }
    }
}

impl eframe::App for RecoRaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.palette = apply_theme(ctx, self.settings.theme);

        // Tick recording countdown if active
        if let Some(deadline) = self.countdown_deadline {
            if Instant::now() >= deadline {
                self.start_recording();
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }

        // Advance playback clock smoothly
        let now = Instant::now();
        let dt_ms = (now - self.last_frame_instant).as_secs_f64() * 1000.0;
        self.last_frame_instant = now;

        let projection = self.projection();
        let total_ms = projection.total_output_duration_ms.max(1000.0);

        if self.is_playing {
            self.playhead_ms += dt_ms;
            if self.playhead_ms >= total_ms {
                self.playhead_ms = 0.0;
            }
            ctx.request_repaint();
        }

        // Sync custom wallpaper image texture (cached on key change)
        self.sync_wallpaper_texture(ctx);

        // Request and upload decoded video frame for the active playhead timestamp
        let source_ms = projection
            .output_to_source_ms(self.playhead_ms)
            .unwrap_or(self.playhead_ms);
        self.poll_video_preview_texture(ctx, source_ms);

        let waiting_first_frame = self.preview_texture.is_none()
            && Path::new(&self.project.video_path).exists()
            && self.video_player.error_message().is_none();

        if !self.is_playing
            && (self.capture.metrics.is_recording.load(Ordering::Relaxed)
                || self.is_export_running()
                || self.model_download_progress.is_some()
                || waiting_first_frame)
        {
            ctx.request_repaint_after(Duration::from_millis(24));
        }

        // Handle core editor keyboard shortcuts
        if !ctx.wants_keyboard_input() {
            let (
                toggle_play,
                do_undo,
                do_redo,
                do_save,
                do_export,
                do_split,
                do_zoom,
                step_delta,
                do_delete,
            ) = ctx.input(|i| {
                let space = i.key_pressed(egui::Key::Space);
                let z_cmd = i.modifiers.command && i.key_pressed(egui::Key::Z);
                let undo = z_cmd && !i.modifiers.shift;
                let redo = z_cmd && i.modifiers.shift;
                let save = i.modifiers.command && i.key_pressed(egui::Key::S);
                let export = i.modifiers.command && i.key_pressed(egui::Key::E);
                let split = !i.modifiers.command && !i.modifiers.alt && i.key_pressed(egui::Key::S);
                let add_z = !i.modifiers.command && !i.modifiers.alt && i.key_pressed(egui::Key::Z);
                let step_ms = if i.modifiers.shift { 1000.0 } else { 100.0 };
                let step = if i.key_pressed(egui::Key::ArrowRight) {
                    step_ms
                } else if i.key_pressed(egui::Key::ArrowLeft) {
                    -step_ms
                } else {
                    0.0
                };
                let del = i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace);
                (space, undo, redo, save, export, split, add_z, step, del)
            });

            if toggle_play && self.workspace == ActiveWorkspace::Studio {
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
                self.refresh_ffmpeg_status();
                self.show_export_modal = true;
            }
            if self.workspace == ActiveWorkspace::Studio {
                if do_split {
                    let next_id = format!("clip-{}", self.project.editor.clip_regions.len() + 1);
                    if let Some(updated) =
                        split_clip_at(&self.project.editor.clip_regions, self.playhead_ms, next_id)
                    {
                        self.push_undo_snapshot();
                        self.project.editor.clip_regions = updated;
                        self.set_status("Split clip at playhead");
                    }
                }
                if do_zoom {
                    self.push_undo_snapshot();
                    let id = format!("zoom-{}", self.project.editor.zoom_regions.len() + 1);
                    let start = self.playhead_ms;
                    self.project.editor.zoom_regions.push(ZoomRegion {
                        id: id.clone(),
                        start_ms: start,
                        end_ms: (start + 2400.0).min(self.source_duration_ms),
                        depth: ZoomDepth::D3,
                        focus: ZoomFocus::default(),
                        follow_cursor: false,
                        easing: None,
                    });
                    self.selected_zoom_id = Some(id);
                    self.inspector_tab = InspectorTab::Zoom;
                }
                if step_delta != 0.0 {
                    self.playhead_ms = (self.playhead_ms + step_delta).clamp(0.0, total_ms);
                }
                if do_delete && self.inspector_tab == InspectorTab::Zoom {
                    if let Some(sel_id) = self.selected_zoom_id.take() {
                        self.push_undo_snapshot();
                        self.project.editor.zoom_regions.retain(|z| z.id != sel_id);
                        self.selected_zoom_id = self
                            .project
                            .editor
                            .zoom_regions
                            .first()
                            .map(|z| z.id.clone());
                    }
                }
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
