//! Windows Media Foundation hardware/software H.264 MP4 sink writer.
//! Mirrors Recordly's `mf_encoder.cpp` NV12 -> H.264 encoding design directly in Rust,
//! with RAII MF/COM cleanup and configurable bitrate per ExportQuality tier.

use crate::CaptureError;
use std::path::Path;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFByteStream, IMFMediaBuffer, IMFMediaType, IMFSample, IMFSinkWriter,
    MFCreateAttributes, MFCreateMediaType, MFCreateMemoryBuffer, MFCreateSample,
    MFCreateSinkWriterFromURL, MFMediaType_Video, MFShutdown, MFStartup, MFVideoFormat_H264,
    MFVideoFormat_NV12, MFVideoInterlace_Progressive, MF_MT_AVG_BITRATE, MF_MT_FRAME_RATE,
    MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE, MF_MT_PIXEL_ASPECT_RATIO,
    MF_MT_SUBTYPE, MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, MF_VERSION, MFSTARTUP_NOSOCKET,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

#[inline]
fn pack_u32_pair(high: u32, low: u32) -> u64 {
    ((high as u64) << 32) | (low as u64)
}

struct MfEncoderInitGuard {
    com_inited: bool,
    mf_started: bool,
}

impl MfEncoderInitGuard {
    fn disarm(mut self) -> (bool, bool) {
        let out = (self.com_inited, self.mf_started);
        self.com_inited = false;
        self.mf_started = false;
        out
    }
}

impl Drop for MfEncoderInitGuard {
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

pub struct MfVideoEncoder {
    writer: IMFSinkWriter,
    stream_index: u32,
    width: u32,
    height: u32,
    frame_duration_hns: i64,
    first_timestamp_hns: Option<i64>,
    last_written_hns: i64,
    com_inited: bool,
    mf_started: bool,
    finalized: bool,
}

impl MfVideoEncoder {
    pub fn new(
        output_path: &Path,
        width: u32,
        height: u32,
        fps: u32,
        prefer_hardware: bool,
    ) -> Result<Self, CaptureError> {
        Self::new_with_bitrate(output_path, width, height, fps, prefer_hardware, None)
    }

    pub fn new_with_bitrate(
        output_path: &Path,
        width: u32,
        height: u32,
        fps: u32,
        prefer_hardware: bool,
        target_bitrate_bps: Option<u32>,
    ) -> Result<Self, CaptureError> {
        let w = (width & !1).max(2);
        let h = (height & !1).max(2);
        let fps = fps.clamp(15, 120);

        unsafe {
            let com_ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let mut guard = MfEncoderInitGuard {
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
            let _ = attrs.SetUINT32(
                &MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS,
                if prefer_hardware { 1 } else { 0 },
            );

            let out_hstr = HSTRING::from(output_path.as_os_str());
            let writer = MFCreateSinkWriterFromURL(
                PCWSTR::from_raw(out_hstr.as_ptr()),
                None::<&IMFByteStream>,
                &attrs,
            )
            .map_err(|e| CaptureError::Native(format!("MFCreateSinkWriterFromURL failed: {e}")))?;

            // Output H.264 stream type
            let out_type: IMFMediaType = MFCreateMediaType()
                .map_err(|e| CaptureError::Native(format!("MFCreateMediaType out failed: {e}")))?;
            out_type
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(|e| CaptureError::Native(e.to_string()))?;
            out_type
                .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)
                .map_err(|e| CaptureError::Native(e.to_string()))?;

            // Adaptive bitrate scaled by pixel count & frame rate or explicit quality target
            let pixels = (w as u64) * (h as u64);
            let default_bitrate = ((pixels * (fps as u64) / 8).clamp(8_000_000, 28_000_000)) as u32;
            let bitrate = target_bitrate_bps
                .unwrap_or(default_bitrate)
                .clamp(2_000_000, 45_000_000);

            out_type
                .SetUINT32(&MF_MT_AVG_BITRATE, bitrate)
                .map_err(|e| CaptureError::Native(e.to_string()))?;
            out_type
                .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .map_err(|e| CaptureError::Native(e.to_string()))?;
            out_type
                .SetUINT64(&MF_MT_FRAME_SIZE, pack_u32_pair(w, h))
                .map_err(|e| CaptureError::Native(e.to_string()))?;
            out_type
                .SetUINT64(&MF_MT_FRAME_RATE, pack_u32_pair(fps, 1))
                .map_err(|e| CaptureError::Native(e.to_string()))?;
            out_type
                .SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack_u32_pair(1, 1))
                .map_err(|e| CaptureError::Native(e.to_string()))?;

            let stream_index = writer
                .AddStream(&out_type)
                .map_err(|e| CaptureError::Native(format!("AddStream H264 failed: {e}")))?;

            // Input NV12 stream type
            let in_type: IMFMediaType = MFCreateMediaType()
                .map_err(|e| CaptureError::Native(format!("MFCreateMediaType in failed: {e}")))?;
            in_type
                .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
                .map_err(|e| CaptureError::Native(e.to_string()))?;
            in_type
                .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)
                .map_err(|e| CaptureError::Native(e.to_string()))?;
            in_type
                .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
                .map_err(|e| CaptureError::Native(e.to_string()))?;
            in_type
                .SetUINT64(&MF_MT_FRAME_SIZE, pack_u32_pair(w, h))
                .map_err(|e| CaptureError::Native(e.to_string()))?;
            in_type
                .SetUINT64(&MF_MT_FRAME_RATE, pack_u32_pair(fps, 1))
                .map_err(|e| CaptureError::Native(e.to_string()))?;
            in_type
                .SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack_u32_pair(1, 1))
                .map_err(|e| CaptureError::Native(e.to_string()))?;

            writer
                .SetInputMediaType(stream_index, &in_type, None::<&IMFAttributes>)
                .map_err(|e| CaptureError::Native(format!("SetInputMediaType NV12 failed: {e}")))?;

            writer
                .BeginWriting()
                .map_err(|e| CaptureError::Native(format!("BeginWriting failed: {e}")))?;

            let (com_inited, mf_started) = guard.disarm();

            Ok(Self {
                writer,
                stream_index,
                width: w,
                height: h,
                frame_duration_hns: 10_000_000 / (fps as i64),
                first_timestamp_hns: None,
                last_written_hns: -1,
                com_inited,
                mf_started,
                finalized: false,
            })
        }
    }

    pub fn write_nv12_frame(
        &mut self,
        nv12_bytes: &[u8],
        raw_qpc_hns: i64,
    ) -> Result<(), CaptureError> {
        let expected = ((self.width as usize) * (self.height as usize) * 3) / 2;
        if nv12_bytes.len() < expected {
            return Err(CaptureError::Native("NV12 frame buffer too small".into()));
        }

        let origin = *self.first_timestamp_hns.get_or_insert(raw_qpc_hns);
        let mut pts = (raw_qpc_hns - origin).max(0);
        if pts <= self.last_written_hns {
            pts = self.last_written_hns + self.frame_duration_hns.max(1);
        }

        unsafe {
            let buffer: IMFMediaBuffer = MFCreateMemoryBuffer(expected as u32)
                .map_err(|e| CaptureError::Native(format!("MFCreateMemoryBuffer failed: {e}")))?;
            let mut dst_ptr = std::ptr::null_mut();
            buffer
                .Lock(&mut dst_ptr, None, None)
                .map_err(|e| CaptureError::Native(format!("Buffer Lock failed: {e}")))?;
            std::ptr::copy_nonoverlapping(nv12_bytes.as_ptr(), dst_ptr, expected);
            buffer
                .Unlock()
                .map_err(|e| CaptureError::Native(format!("Buffer Unlock failed: {e}")))?;
            buffer
                .SetCurrentLength(expected as u32)
                .map_err(|e| CaptureError::Native(format!("SetCurrentLength failed: {e}")))?;

            let sample: IMFSample = MFCreateSample()
                .map_err(|e| CaptureError::Native(format!("MFCreateSample failed: {e}")))?;
            sample
                .AddBuffer(&buffer)
                .map_err(|e| CaptureError::Native(format!("AddBuffer failed: {e}")))?;
            sample
                .SetSampleTime(pts)
                .map_err(|e| CaptureError::Native(format!("SetSampleTime failed: {e}")))?;
            sample
                .SetSampleDuration(self.frame_duration_hns)
                .map_err(|e| CaptureError::Native(format!("SetSampleDuration failed: {e}")))?;

            self.writer
                .WriteSample(self.stream_index, &sample)
                .map_err(|e| CaptureError::Native(format!("WriteSample failed: {e}")))?;
        }

        self.last_written_hns = pts;
        Ok(())
    }

    pub fn finalize(&mut self) -> Result<(), CaptureError> {
        if self.finalized {
            return Ok(());
        }
        self.finalized = true;
        unsafe {
            self.writer
                .Finalize()
                .map_err(|e| CaptureError::Native(format!("MF Finalize failed: {e}")))?;
        }
        Ok(())
    }
}

impl Drop for MfVideoEncoder {
    fn drop(&mut self) {
        if !self.finalized {
            let _ = self.finalize();
        }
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
