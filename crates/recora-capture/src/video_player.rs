//! Asynchronous non-blocking preview video frame player backed by Windows Media Foundation.
//! Keeps UI locked at 60 FPS with minimal RAM (single decoded frame buffer).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct PreviewFrame {
    pub width: u32,
    pub height: u32,
    pub duration_ms: f64,
    pub fps: f64,
    pub timestamp_ms: f64,
    pub generation: u64,
    pub rgba: Vec<u8>,
}

pub struct PreviewVideoPlayer {
    loaded_path: Option<PathBuf>,
    target_ms_bits: Arc<AtomicU64>,
    stop_flag: Arc<AtomicBool>,
    latest_frame: Arc<Mutex<Option<PreviewFrame>>>,
    error_message: Arc<Mutex<Option<String>>>,
    worker: Option<JoinHandle<()>>,
}

impl Default for PreviewVideoPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl PreviewVideoPlayer {
    pub fn new() -> Self {
        Self {
            loaded_path: None,
            target_ms_bits: Arc::new(AtomicU64::new(0)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            latest_frame: Arc::new(Mutex::new(None)),
            error_message: Arc::new(Mutex::new(None)),
            worker: None,
        }
    }

    pub fn open_path(&mut self, path: &Path) {
        if self.loaded_path.as_deref() == Some(path) {
            return;
        }
        self.close();

        if !path.exists() {
            if let Ok(mut e) = self.error_message.lock() {
                *e = Some(format!("Video file not found: {}", path.display()));
            }
            return;
        }

        self.loaded_path = Some(path.to_path_buf());
        self.stop_flag = Arc::new(AtomicBool::new(false));
        self.target_ms_bits = Arc::new(AtomicU64::new(0.0_f64.to_bits()));
        if let Ok(mut f) = self.latest_frame.lock() {
            *f = None;
        }
        if let Ok(mut e) = self.error_message.lock() {
            *e = None;
        }

        #[cfg(target_os = "windows")]
        {
            let path_owned = path.to_path_buf();
            let stop = Arc::clone(&self.stop_flag);
            let target_bits = Arc::clone(&self.target_ms_bits);
            let frame_slot = Arc::clone(&self.latest_frame);
            let err_slot = Arc::clone(&self.error_message);

            let handle = std::thread::Builder::new()
                .name("recora-mf-preview-decoder".into())
                .spawn(move || {
                    let mut decoder = match crate::mf_decoder::MfVideoDecoder::open(&path_owned) {
                        Ok(d) => d,
                        Err(err) => {
                            if let Ok(mut e) = err_slot.lock() {
                                *e = Some(err.to_string());
                            }
                            return;
                        }
                    };

                    let mut last_requested = -1.0_f64;
                    let mut generation: u64 = 0;

                    while !stop.load(Ordering::Relaxed) {
                        let req_ms = f64::from_bits(target_bits.load(Ordering::Relaxed));
                        if (req_ms - last_requested).abs() >= 12.0 || generation == 0 {
                            last_requested = req_ms;
                            let info = decoder.info.clone();
                            match decoder.decode_rgba_at_ms(req_ms) {
                                Ok(rgba) => {
                                    generation += 1;
                                    if let Ok(mut slot) = frame_slot.lock() {
                                        *slot = Some(PreviewFrame {
                                            width: info.width,
                                            height: info.height,
                                            duration_ms: info.duration_ms,
                                            fps: info.fps,
                                            timestamp_ms: req_ms,
                                            generation,
                                            rgba: rgba.to_vec(),
                                        });
                                    }
                                }
                                Err(err) => {
                                    if let Ok(mut e) = err_slot.lock() {
                                        *e = Some(err.to_string());
                                    }
                                }
                            }
                        } else {
                            std::thread::sleep(Duration::from_millis(8));
                        }
                    }
                })
                .ok();
            self.worker = handle;
        }
    }

    pub fn request_time_ms(&self, source_ms: f64) {
        self.target_ms_bits
            .store(source_ms.max(0.0).to_bits(), Ordering::Relaxed);
    }

    pub fn latest_frame(&self) -> Option<PreviewFrame> {
        self.latest_frame.lock().ok().and_then(|g| g.clone())
    }

    pub fn error_message(&self) -> Option<String> {
        self.error_message.lock().ok().and_then(|g| g.clone())
    }

    pub fn close(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
        self.loaded_path = None;
    }
}

impl Drop for PreviewVideoPlayer {
    fn drop(&mut self) {
        self.close();
    }
}
