//! Windows Media Foundation hardware/software H.264 MP4 sink writer.
//! Mirrors Recordly's `mf_encoder.cpp` NV12 -> H.264 encoding design directly in Rust.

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

#[inline]
fn pack_u32_pair(high: u32, low: u32) -> u64 {
    ((high as u64) << 32) | (low as u64)
}

pub struct MfVideoEncoder {
    writer: IMFSinkWriter,
    stream_index: u32,
    width: u32,
    height: u32,
    frame_duration_hns: i64,
    first_timestamp_hns: Option<i64>,
    last_written_hns: i64,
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
        let w = (width & !1).max(2);
        let h = (height & !1).max(2);
        let fps = fps.clamp(15, 120);

        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET)
                .map_err(|e| CaptureError::Native(format!("MFStartup failed: {e}")))?;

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

            // High-quality adaptive bitrate scaled by pixel count & frame rate (8–24 Mbps)
            let pixels = (w as u64) * (h as u64);
            let bitrate = ((pixels * (fps as u64) / 8).clamp(8_000_000, 24_000_000)) as u32;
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

            Ok(Self {
                writer,
                stream_index,
                width: w,
                height: h,
                frame_duration_hns: 10_000_000 / (fps as i64),
                first_timestamp_hns: None,
                last_written_hns: -1,
                mf_started: true,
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
    }
}
