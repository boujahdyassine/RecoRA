//! Windows 10 display, window, wallpaper, theme, and capture-exclusion utilities.

use crate::{CaptureRect, CaptureSource, CaptureSourceKind};
use std::ffi::c_void;
use std::mem::size_of;
use std::path::PathBuf;
use windows::core::{w, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
    MONITORINFOF_PRIMARY,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    IsIconic, IsWindowVisible, SetWindowDisplayAffinity, SystemParametersInfoW, GWL_EXSTYLE,
    SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    WS_EX_LAYERED, WS_EX_TRANSPARENT,
};

pub fn enumerate_all_sources() -> Vec<CaptureSource> {
    let mut sources = enumerate_monitors();
    sources.extend(enumerate_pickable_windows());
    sources
}

pub fn enumerate_monitors() -> Vec<CaptureSource> {
    let mut monitors: Vec<CaptureSource> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(monitor_enum_proc),
            LPARAM(&mut monitors as *mut Vec<CaptureSource> as isize),
        );
    }
    monitors
}

unsafe extern "system" fn monitor_enum_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<CaptureSource>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;

    if GetMonitorInfoW(hmonitor, &mut info.monitorInfo as *mut MONITORINFO).as_bool() {
        let r = info.monitorInfo.rcMonitor;
        let width = (r.right - r.left).max(0) as u32;
        let height = (r.bottom - r.top).max(0) as u32;
        let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;
        let idx = list.len() + 1;
        let name = if is_primary {
            format!("Display {idx} (Primary · {width}x{height})")
        } else {
            format!("Display {idx} ({width}x{height})")
        };

        list.push(CaptureSource {
            id: format!("display-{}", hmonitor.0 as isize),
            name,
            bounds: CaptureRect {
                x: r.left,
                y: r.top,
                width,
                height,
            },
            kind: CaptureSourceKind::Display {
                monitor_handle: hmonitor.0 as isize,
                is_primary,
            },
        });
    }
    BOOL(1)
}

pub fn enumerate_pickable_windows() -> Vec<CaptureSource> {
    let mut windows_list: Vec<CaptureSource> = Vec::new();
    unsafe {
        let _ = EnumWindows(
            Some(window_enum_proc),
            LPARAM(&mut windows_list as *mut Vec<CaptureSource> as isize),
        );
    }
    windows_list
}

unsafe extern "system" fn window_enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<CaptureSource>);
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }

    // Filter click-through overlay windows (WS_EX_LAYERED | WS_EX_TRANSPARENT)
    let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    let click_through = WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0;
    if (ex_style & click_through) == click_through {
        return BOOL(1);
    }

    // Filter DWM-cloaked UWP/virtual-desktop windows
    let mut cloaked: u32 = 0;
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut c_void,
        size_of::<u32>() as u32,
    )
    .is_ok()
        && cloaked != 0
    {
        return BOOL(1);
    }

    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return BOOL(1);
    }
    let mut title_buf = vec![0u16; (len as usize) + 1];
    let copied = GetWindowTextW(hwnd, &mut title_buf);
    if copied <= 0 {
        return BOOL(1);
    }
    let title = String::from_utf16_lossy(&title_buf[..copied as usize]).trim().to_string();
    if title.is_empty() || title == "Program Manager" {
        return BOOL(1);
    }

    let mut rect = RECT::default();
    let got_bounds = DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        &mut rect as *mut RECT as *mut c_void,
        size_of::<RECT>() as u32,
    )
    .is_ok()
        || GetWindowRect(hwnd, &mut rect).is_ok();

    if !got_bounds || rect.right <= rect.left || rect.bottom <= rect.top {
        return BOOL(1);
    }

    let width = (rect.right - rect.left) as u32;
    let height = (rect.bottom - rect.top) as u32;
    if width < 64 || height < 64 {
        return BOOL(1);
    }

    list.push(CaptureSource {
        id: format!("window-{}", hwnd.0 as isize),
        name: title,
        bounds: CaptureRect {
            x: rect.left,
            y: rect.top,
            width,
            height,
        },
        kind: CaptureSourceKind::Window {
            hwnd: hwnd.0 as isize,
        },
    });
    BOOL(1)
}

/// Excludes RecoRA's floating HUD or editor window from screen recordings (`WDA_EXCLUDEFROMCAPTURE`).
pub fn set_window_capture_excluded(hwnd_raw: isize, excluded: bool) -> bool {
    let hwnd = HWND(hwnd_raw as *mut c_void);
    let affinity = if excluded {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    unsafe { SetWindowDisplayAffinity(hwnd, affinity).is_ok() }
}

/// Reads Windows 10 `AppsUseLightTheme` registry key (`0` = Dark, `1` = Light).
pub fn is_windows_dark_theme() -> bool {
    let mut value: u32 = 0;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut c_void),
            Some(&mut size),
        )
    };
    if status.is_ok() {
        value == 0
    } else {
        true
    }
}

/// Queries the active Windows desktop wallpaper image file path.
pub fn desktop_wallpaper_path() -> Option<PathBuf> {
    let mut buf = [0u16; 512];
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    if !ok {
        return None;
    }
    let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let path_str = String::from_utf16_lossy(&buf[..nul]);
    if path_str.is_empty() {
        None
    } else {
        Some(PathBuf::from(path_str))
    }
}
