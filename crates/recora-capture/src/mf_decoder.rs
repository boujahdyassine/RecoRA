//! Native Windows 10 Media Foundation MP4/MOV video frame decoder (`IMFSourceReader`).
//! Decodes real video frames to top-down RGBA8 with automatic stride & media-type
//! change handling across Intel, AMD, and NVIDIA drivers.

use crate::CaptureError;
use std::path::Path;
use windows::core::{GUID, HSTRING, PCWSTR};
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaBuffer, IMFMediaType, IMFSample, IMFSourceReader, MFCreateAttributes,
    MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Video, MFShutdown, MFStartup,
    MFVideoFormat_RGB32, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_PD_DURATION, MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING,
    MF_VERSION, MFSTARTUP_NOSOCKET,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

// Exact Win32 ABI constants from mfreadwrite.h
const MF_FIRST_VIDEO_STREAM: u32 = 0xFFFF_FFFC; // MF_SOURCE_READER_FIRST_VIDEO_STREAM
const MF_MEDIA_SOURCE: u32 = 0xFFFF_FFFF; // MF_SOURCE_READER_MEDIASOURCE
const MF_FLAG_ENDOFSTREAM: u32 = 0x0000_0002; // MF_SOURCE_READERF_ENDOFSTREAM
const MF_FLAG_CURRENTMEDIATYPECHANGED: u32 = 0x0000_0020; // MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED

#[inline]
fn unpack_u32_pair(packed: u64) -> (u32, u32) {
    ((packed >> 32) as u32, (packed & 0xFFFF_FFFF) as u32)
}

/// Runs `f` with a stack-allocated `VT_I8` `PROPVARIANT` using the frozen Win32 x86_64 ABI layout,
/// inferring the exact `windows-rs` `PROPVARIANT` type directly from the Media Foundation call site.
fn with_propvariant_i64<T, R>(value: i64, f: impl FnOnce(*const T) -> R) -> R {
    assert!(std::mem::size_of::<T>() >= 16);
    let mut pv: T = unsafe { std::mem::zeroed() };
    let ptr = &mut pv as *mut T as *mut u8;
    unsafe {
        *(ptr as *mut u16) = 20u16; // VT_I8
        *(ptr.add(8) as *mut i64) = value;
    }
    f(&pv as *const T)
}

/// Extracts `VT_UI8` (21) or `VT_I8` (20) from a `PROPVARIANT` using the Win32 x86_64 ABI layout.
fn propvariant_to_u64<T>(pv: &T) -> Option<u64> {
    if std::mem::size_of::<T>() < 16 {
        return None;
    }
    let ptr = pv as *const T as *const u8;
    unsafe {
        let vt = *(ptr as *const u16);
        if vt == 21 || vt == 20 {
            Some(*(ptr.add(8) as *const u64))
        } else {
            None
        }
    }
}

struct MfInitGuard {
    com_inited: bool,
    mf_started: bool,
}

impl MfInitGuard {
    fn disarm(mut self) -> (bool, bool) {
        let out = (self.com_inited, self.mf_started);
        self.com_inited = false;
        self.mf_started = false;
        out
    }
}

impl Drop for MfInitGuard {
    fn drop(&mut self) {
        if self.mf_started {
            unsafe {
                let _ = MFShutdown();
            }
        }
        if self.com_inited {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct DecodedVideoInfo {
    pub width: u32,
    pub height: u32,
    pub duration_ms: f64,
    pub fps: f64,
}

pub struct MfVideoDecoder {
    reader: IMFSourceReader,
    pub info: DecodedVideoInfo,
    stride: i32,
    has_explicit_stride: bool,
    last_ts_ms: f64,
    rgba_frame: Vec<u8>,
    com_inited: bool,
    mf_started: bool,
}

impl MfVideoDecoder {
    pub fn open(path: &Path) -> Result<Self, CaptureError> {
        if !path.exists() {
            return Err(CaptureError::Native(format!(
                "Video file does not exist: {}",
                path.display()
            )));
        }

        unsafe {
            let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let mut guard = MfInitGuard {
                com_inited: com_ok,
                mf_started: false,
            };

            MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET)
                .map_err(|e| CaptureError::Native(format!("MFStartup failed: {e}")))?;
            guard.mf_started = true;

            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 2)
                .map_err(|e| CaptureError::Native(format!("MFCreateAttributes failed: {e}")))?;
            let attrs = attrs.ok_or_else(|| CaptureError::Native("Missing IMFAttributes".into()))?;
            let _ = attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);

            let url_hstr = HSTRING::from(path.as_os_str());
            let reader = MFCreateSourceReaderFromURL(PCWSTR::from_raw(url_hstr.as_ptr()), &attrs)
                .map_err(|e| {
                    CaptureError::Native(format!("MFCreateSourceReaderFromURL failed: {e}"))
                })?;

            // Request uncompressed 32-bit RGB32 (BGRX) frames
            let out_type: IMFMediaType = MFCreateMediaType()
                .map_err(|e| CaptureError::Native(format!("MFCreateMediaType failed: {e}")))?;
            out_type
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(|e| CaptureError::Native(e.to_string()))?;
            out_type
                .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
                .map_err(|e| CaptureError::Native(e.to_string()))?;

            reader
                .SetCurrentMediaType(MF_FIRST_VIDEO_STREAM, None, &out_type)
                .map_err(|e| {
                    CaptureError::Native(format!("SetCurrentMediaType RGB32 failed: {e}"))
                })?;

            let actual: IMFMediaType = reader
                .GetCurrentMediaType(MF_FIRST_VIDEO_STREAM)
                .map_err(|e| CaptureError::Native(format!("GetCurrentMediaType failed: {e}")))?;

            let packed_size = actual
                .GetUINT64(&MF_MT_FRAME_SIZE)
                .map_err(|e| CaptureError::Native(format!("GetUINT64 frame size failed: {e}")))?;
            let (width, height) = unpack_u32_pair(packed_size);
            let width = width.max(2);
            let height = height.max(2);

            let fps = actual
                .GetUINT64(&MF_MT_FRAME_RATE)
                .ok()
                .map(unpack_u32_pair)
                .filter(|(_, den)| *den > 0)
                .map(|(num, den)| (num as f64) / (den as f64))
                .unwrap_or(30.0)
                .clamp(1.0, 240.0);

            let (stride, has_explicit_stride) = match actual.GetUINT32(&MF_MT_DEFAULT_STRIDE) {
                Ok(v) => (v as i32, true),
                Err(_) => ((width * 4) as i32, false),
            };

            let duration_ms = reader
                .GetPresentationAttribute(MF_MEDIA_SOURCE, &MF_PD_DURATION)
                .ok()
                .and_then(|pv| propvariant_to_u64(&pv))
                .map(|hns| (hns as f64) / 10_000.0)
                .unwrap_or(0.0);

            let rgba_frame = vec![0u8; (width as usize) * (height as usize) * 4];
            let (com_inited, mf_started) = guard.disarm();

            Ok(Self {
                reader,
                info: DecodedVideoInfo {
                    width,
                    height,
                    duration_ms,
                    fps,
                },
                stride,
                has_explicit_stride,
                last_ts_ms: -10_000.0,
                rgba_frame,
                com_inited,
                mf_started,
            })
        }
    }

    fn refresh_media_type(&mut self) {
        unsafe {
            if let Ok(actual) = self.reader.GetCurrentMediaType(MF_FIRST_VIDEO_STREAM) {
                if let Ok(packed) = actual.GetUINT64(&MF_MT_FRAME_SIZE) {
                    let (w, h) = unpack_u32_pair(packed);
                    if w >= 2 && h >= 2 {
                        self.info.width = w;
                        self.info.height = h;
                        self.rgba_frame.resize((w as usize) * (h as usize) * 4, 255);
                    }
                }
                match actual.GetUINT32(&MF_MT_DEFAULT_STRIDE) {
                    Ok(v) => {
                        self.stride = v as i32;
                        self.has_explicit_stride = true;
                    }
                    Err(_) => {
                        self.stride = (self.info.width * 4) as i32;
                        self.has_explicit_stride = false;
                    }
                }
            }
        }
    }

    /// Decodes the closest video frame at `target_ms` into an internal top-down RGBA8 buffer.
    pub fn decode_rgba_at_ms(&mut self, target_ms: f64) -> Result<&[u8], CaptureError> {
        let clamped_ms = if self.info.duration_ms > 0.0 {
            target_ms.clamp(0.0, (self.info.duration_ms - 1.0).max(0.0))
        } else {
            target_ms.max(0.0)
        };

        // Seek if jumping backward or more than 900ms forward; otherwise step forward smoothly
        let need_seek = clamped_ms < self.last_ts_ms - 25.0 || (clamped_ms - self.last_ts_ms) > 900.0;
        if need_seek {
            let target_hns = (clamped_ms * 10_000.0).round() as i64;
            unsafe {
                let _ = with_propvariant_i64(target_hns, |pv_ptr| {
                    self.reader.SetCurrentPosition(&GUID::zeroed(), pv_ptr)
                });
            }
            self.last_ts_ms = -10_000.0;
        }

        // Read samples until we reach target_ms (with safety iteration bound)
        let mut latest_sample: Option<(IMFSample, f64)> = None;
        for _ in 0..90 {
            let mut actual_idx: u32 = 0;
            let mut flags: u32 = 0;
            let mut ts_hns: i64 = 0;
            let mut sample: Option<IMFSample> = None;

            let hr = unsafe {
                self.reader.ReadSample(
                    MF_FIRST_VIDEO_STREAM,
                    0,
                    Some(&mut actual_idx as *mut u32),
                    Some(&mut flags as *mut u32),
                    Some(&mut ts_hns as *mut i64),
                    Some(&mut sample as *mut Option<IMFSample>),
                )
            };
            if hr.is_err() {
                break;
            }
            if (flags & MF_FLAG_CURRENTMEDIATYPECHANGED) != 0 {
                self.refresh_media_type();
            }
            if let Some(s) = sample {
                let ts_ms = (ts_hns as f64) / 10_000.0;
                latest_sample = Some((s, ts_ms));
                if ts_ms + (500.0 / self.info.fps.max(15.0)) >= clamped_ms {
                    break;
                }
            }
            if (flags & MF_FLAG_ENDOFSTREAM) != 0 {
                break;
            }
        }

        if let Some((sample, ts_ms)) = latest_sample {
            self.copy_sample_to_rgba(&sample)?;
            self.last_ts_ms = ts_ms;
        }

        Ok(&self.rgba_frame)
    }

    fn copy_sample_to_rgba(&mut self, sample: &IMFSample) -> Result<(), CaptureError> {
        let w = self.info.width as usize;
        let h = self.info.height as usize;
        let row_bytes = w * 4;
        let bottom_up = self.stride < 0;

        unsafe {
            let buffer: IMFMediaBuffer = sample
                .ConvertToContiguousBuffer()
                .map_err(|e| CaptureError::Native(format!("ConvertToContiguousBuffer: {e}")))?;
            let mut src_ptr = std::ptr::null_mut();
            let mut cur_len: u32 = 0;
            buffer
                .Lock(&mut src_ptr, None, Some(&mut cur_len as *mut u32))
                .map_err(|e| CaptureError::Native(format!("IMFMediaBuffer Lock: {e}")))?;

            let available = cur_len as usize;
            let abs_stride = if self.has_explicit_stride {
                (self.stride.unsigned_abs() as usize).max(row_bytes)
            } else if h > 0 && available >= h * row_bytes && available % h == 0 {
                (available / h).max(row_bytes)
            } else {
                row_bytes
            };

            let src = std::slice::from_raw_parts(src_ptr as *const u8, available);
            let dst = &mut self.rgba_frame;

            for y in 0..h {
                let src_y = if bottom_up { h - 1 - y } else { y };
                let src_off = src_y * abs_stride;
                if src_off + row_bytes > available {
                    break;
                }
                let src_row = &src[src_off..src_off + row_bytes];
                let dst_row = &mut dst[y * row_bytes..(y + 1) * row_bytes];
                // RGB32 in Media Foundation is BGRX -> swizzle to RGBA with opaque alpha 255
                for px in 0..w {
                    let i = px * 4;
                    dst_row[i] = src_row[i + 2];
                    dst_row[i + 1] = src_row[i + 1];
                    dst_row[i + 2] = src_row[i];
                    dst_row[i + 3] = 255;
                }
            }

            let _ = buffer.Unlock();
        }
        Ok(())
    }
}

impl Drop for MfVideoDecoder {
    fn drop(&mut self) {
        if self.mf_started {
            unsafe {
                let _ = MFShutdown();
            }
        }
        if self.com_inited {
            unsafe {
                CoUninitialize();
            }
        }
    }
}
