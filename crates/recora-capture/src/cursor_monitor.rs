//! High-frequency (120Hz) Win32 cursor position, canonical cursor shape, and click event monitor.

use crate::{CaptureError, CaptureLiveMetrics, CaptureRect};
use recora_core::CursorVisualType;
use recora_timeline::{CursorClickEvent, CursorTelemetry, CursorTelemetrySample, MouseButton};
use std::mem::size_of;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorInfo, LoadCursorW, CURSORINFO, CURSOR_SHOWING, HCURSOR, IDC_ARROW, IDC_CROSS,
    IDC_HAND, IDC_IBEAM, IDC_NO, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE,
};

struct SystemCursorHandles {
    arrow: HCURSOR,
    ibeam: HCURSOR,
    hand: HCURSOR,
    cross: HCURSOR,
    size_we: HCURSOR,
    size_ns: HCURSOR,
    no: HCURSOR,
    size_all: HCURSOR,
    size_nwse: HCURSOR,
    size_nesw: HCURSOR,
}

impl SystemCursorHandles {
    fn load() -> Self {
        unsafe {
            let inst = HINSTANCE::default();
            Self {
                arrow: LoadCursorW(inst, IDC_ARROW).unwrap_or_default(),
                ibeam: LoadCursorW(inst, IDC_IBEAM).unwrap_or_default(),
                hand: LoadCursorW(inst, IDC_HAND).unwrap_or_default(),
                cross: LoadCursorW(inst, IDC_CROSS).unwrap_or_default(),
                size_we: LoadCursorW(inst, IDC_SIZEWE).unwrap_or_default(),
                size_ns: LoadCursorW(inst, IDC_SIZENS).unwrap_or_default(),
                no: LoadCursorW(inst, IDC_NO).unwrap_or_default(),
                size_all: LoadCursorW(inst, IDC_SIZEALL).unwrap_or_default(),
                size_nwse: LoadCursorW(inst, IDC_SIZENWSE).unwrap_or_default(),
                size_nesw: LoadCursorW(inst, IDC_SIZENESW).unwrap_or_default(),
            }
        }
    }

    fn classify(&self, h: HCURSOR) -> CursorVisualType {
        if h == self.ibeam {
            CursorVisualType::Text
        } else if h == self.hand {
            CursorVisualType::Pointer
        } else if h == self.cross {
            CursorVisualType::Crosshair
        } else if h == self.size_we {
            CursorVisualType::ResizeEw
        } else if h == self.size_ns {
            CursorVisualType::ResizeNs
        } else if h == self.no {
            CursorVisualType::NotAllowed
        } else if h == self.size_all {
            CursorVisualType::Move
        } else if h == self.size_nwse {
            CursorVisualType::ResizeNwse
        } else if h == self.size_nesw {
            CursorVisualType::ResizeNesw
        } else {
            let _ = self.arrow;
            CursorVisualType::Arrow
        }
    }
}

pub fn run_cursor_monitor(
    bounds: CaptureRect,
    output_path: PathBuf,
    stop_flag: Arc<AtomicBool>,
    metrics: Arc<CaptureLiveMetrics>,
) -> Result<(), CaptureError> {
    let handles = SystemCursorHandles::load();
    let mut telemetry = CursorTelemetry::default();
    let started = Instant::now();
    let mut prev_l = false;
    let mut prev_r = false;
    let mut prev_m = false;

    let inv_w = 1.0 / (bounds.width.max(1) as f32);
    let inv_h = 1.0 / (bounds.height.max(1) as f32);

    while !stop_flag.load(Ordering::Relaxed) {
        if !metrics.is_paused.load(Ordering::Relaxed) {
            let time_ms = started.elapsed().as_secs_f64() * 1000.0;
            let mut ci = CURSORINFO {
                cbSize: size_of::<CURSORINFO>() as u32,
                ..Default::default()
            };

            if unsafe { GetCursorInfo(&mut ci).is_ok() } {
                let visible = (ci.flags.0 & CURSOR_SHOWING.0) != 0;
                let nx = ((ci.ptScreenPos.x - bounds.x) as f32 * inv_w).clamp(-0.2, 1.2);
                let ny = ((ci.ptScreenPos.y - bounds.y) as f32 * inv_h).clamp(-0.2, 1.2);
                let shape = handles.classify(ci.hCursor);

                telemetry.samples.push(CursorTelemetrySample {
                    time_ms,
                    x: nx,
                    y: ny,
                    shape,
                    visible,
                });

                let l_down = unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 };
                let r_down = unsafe { (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16 & 0x8000) != 0 };
                let m_down = unsafe { (GetAsyncKeyState(VK_MBUTTON.0 as i32) as u16 & 0x8000) != 0 };

                if l_down && !prev_l {
                    telemetry.clicks.push(CursorClickEvent {
                        time_ms,
                        x: nx,
                        y: ny,
                        button: MouseButton::Left,
                    });
                }
                if r_down && !prev_r {
                    telemetry.clicks.push(CursorClickEvent {
                        time_ms,
                        x: nx,
                        y: ny,
                        button: MouseButton::Right,
                    });
                }
                if m_down && !prev_m {
                    telemetry.clicks.push(CursorClickEvent {
                        time_ms,
                        x: nx,
                        y: ny,
                        button: MouseButton::Middle,
                    });
                }
                prev_l = l_down;
                prev_r = r_down;
                prev_m = m_down;
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }

    telemetry.save_to_path(&output_path)?;
    Ok(())
}
