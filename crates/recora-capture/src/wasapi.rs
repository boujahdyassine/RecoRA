//! Windows WASAPI system audio loopback & microphone capture to uncompressed PCM WAV,
//! with live RMS level metering and silent-gap preservation.

use crate::{CaptureError, CaptureLiveMetrics};
use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use windows::core::IUnknown;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
    MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};

fn write_wav_header<W: Write>(
    writer: &mut W,
    sample_rate: u32,
    channels: u16,
    data_bytes: u32,
) -> std::io::Result<()> {
    let bits_per_sample: u16 = 16;
    let block_align = channels * (bits_per_sample / 8);
    let byte_rate = sample_rate * (block_align as u32);
    let chunk_size = 36u32.saturating_add(data_bytes);

    writer.write_all(b"RIFF")?;
    writer.write_all(&chunk_size.to_le_bytes())?;
    writer.write_all(b"WAVE")?;
    writer.write_all(b"fmt ")?;
    writer.write_all(&16u32.to_le_bytes())?;
    writer.write_all(&1u16.to_le_bytes())?; // PCM
    writer.write_all(&channels.to_le_bytes())?;
    writer.write_all(&sample_rate.to_le_bytes())?;
    writer.write_all(&byte_rate.to_le_bytes())?;
    writer.write_all(&block_align.to_le_bytes())?;
    writer.write_all(&bits_per_sample.to_le_bytes())?;
    writer.write_all(b"data")?;
    writer.write_all(&data_bytes.to_le_bytes())?;
    Ok(())
}

/// Runs WASAPI capture (`is_loopback = true` for desktop audio, `false` for default microphone).
pub fn run_wasapi_capture(
    is_loopback: bool,
    output_path: PathBuf,
    stop_flag: Arc<AtomicBool>,
    metrics: Arc<CaptureLiveMetrics>,
) -> Result<(), CaptureError> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    let res = (|| -> Result<(), CaptureError> {
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None::<&IUnknown>, CLSCTX_ALL)
                    .map_err(|e| CaptureError::Native(format!("MMDeviceEnumerator failed: {e}")))?;

            let flow = if is_loopback { eRender } else { eCapture };
            let device = enumerator
                .GetDefaultAudioEndpoint(flow, eConsole)
                .map_err(|e| CaptureError::Native(format!("GetDefaultAudioEndpoint failed: {e}")))?;

            let audio_client: IAudioClient = device
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| CaptureError::Native(format!("Activate IAudioClient failed: {e}")))?;

            let mix_fmt_ptr: *mut WAVEFORMATEX = audio_client
                .GetMixFormat()
                .map_err(|e| CaptureError::Native(format!("GetMixFormat failed: {e}")))?;
            let mix_fmt = *mix_fmt_ptr;
            let sample_rate = mix_fmt.nSamplesPerSec;
            let channels = mix_fmt.nChannels.max(1);
            let bits = mix_fmt.wBitsPerSample;

            let flags = if is_loopback {
                AUDCLNT_STREAMFLAGS_LOOPBACK
            } else {
                0
            };

            audio_client
                .Initialize(
                    AUDCLNT_SHAREMODE_SHARED,
                    flags,
                    10_000_000, // 1s buffer
                    0,
                    mix_fmt_ptr,
                    None,
                )
                .map_err(|e| CaptureError::Native(format!("IAudioClient::Initialize failed: {e}")))?;

            let capture_client: IAudioCaptureClient = audio_client
                .GetService()
                .map_err(|e| CaptureError::Native(format!("GetService IAudioCaptureClient failed: {e}")))?;

            let mut file = File::create(&output_path)?;
            write_wav_header(&mut file, sample_rate, channels, 0)?;

            audio_client
                .Start()
                .map_err(|e| CaptureError::Native(format!("IAudioClient::Start failed: {e}")))?;

            let mut total_data_bytes: u32 = 0;
            let mut pcm_scratch: Vec<u8> = Vec::with_capacity(16384);

            while !stop_flag.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(8));
                loop {
                    let packet_len = capture_client.GetNextPacketSize().unwrap_or(0);
                    if packet_len == 0 {
                        break;
                    }
                    let mut data_ptr = std::ptr::null_mut();
                    let mut num_frames = 0u32;
                    let mut buf_flags = 0u32;
                    if capture_client
                        .GetBuffer(&mut data_ptr, &mut num_frames, &mut buf_flags, None, None)
                        .is_err()
                    {
                        break;
                    }

                    if !metrics.is_paused.load(Ordering::Relaxed) && num_frames > 0 {
                        let sample_count = (num_frames as usize) * (channels as usize);
                        pcm_scratch.clear();
                        let mut sum_sq: f64 = 0.0;

                        if (buf_flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)) != 0
                            || data_ptr.is_null()
                        {
                            pcm_scratch.resize(sample_count * 2, 0);
                        } else if bits == 32 {
                            let floats =
                                std::slice::from_raw_parts(data_ptr as *const f32, sample_count);
                            pcm_scratch.reserve(sample_count * 2);
                            for &f in floats {
                                let clamped = f.clamp(-1.0, 1.0);
                                sum_sq += (clamped as f64) * (clamped as f64);
                                let s = (clamped * 32767.0) as i16;
                                pcm_scratch.extend_from_slice(&s.to_le_bytes());
                            }
                        } else {
                            let ints =
                                std::slice::from_raw_parts(data_ptr as *const i16, sample_count);
                            pcm_scratch.reserve(sample_count * 2);
                            for &s in ints {
                                let norm = (s as f64) / 32768.0;
                                sum_sq += norm * norm;
                                pcm_scratch.extend_from_slice(&s.to_le_bytes());
                            }
                        }

                        if sample_count > 0 {
                            let rms = (sum_sq / (sample_count as f64)).sqrt();
                            let level_milli = (rms * 1000.0).clamp(0.0, 1000.0) as u32;
                            metrics
                                .audio_level_milli
                                .store(level_milli, Ordering::Relaxed);
                        }

                        let _ = file.write_all(&pcm_scratch);
                        total_data_bytes =
                            total_data_bytes.saturating_add(pcm_scratch.len() as u32);
                    }

                    let _ = capture_client.ReleaseBuffer(num_frames);
                }
            }

            let _ = audio_client.Stop();
            CoTaskMemFree(Some(mix_fmt_ptr as *const _));

            file.seek(SeekFrom::Start(0))?;
            write_wav_header(&mut file, sample_rate, channels, total_data_bytes)?;
            file.flush()?;
            Ok(())
        }
    })();

    unsafe {
        CoUninitialize();
    }
    res
}
