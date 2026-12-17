//! Windows Graphics Capture (WGC) session with D3D11 staging readback feeding Media Foundation.

use crate::color::bgra_to_nv12_bt709;
use crate::mf_encoder::MfVideoEncoder;
use crate::{CaptureError, CaptureLiveMetrics, CaptureSource, CaptureSourceKind};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use windows::core::Interface;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_BOX,
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{IDXGIAdapter, IDXGIDevice};
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};

fn qpc_now_hns(freq: i64) -> i64 {
    let mut counter: i64 = 0;
    unsafe {
        let _ = QueryPerformanceCounter(&mut counter);
    }
    ((counter as i128 * 10_000_000) / (freq.max(1) as i128)) as i64
}

fn create_d3d11_device() -> Result<(ID3D11Device, ID3D11DeviceContext), CaptureError> {
    let mut device: Option<ID3D11Device> = None;
    let mut context: Option<ID3D11DeviceContext> = None;
    unsafe {
        D3D11CreateDevice(
            None::<&IDXGIAdapter>,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
        .map_err(|e| CaptureError::Native(format!("D3D11CreateDevice failed: {e}")))?;
    }
    Ok((
        device.ok_or_else(|| CaptureError::Native("Missing D3D11 device".into()))?,
        context.ok_or_else(|| CaptureError::Native("Missing D3D11 context".into()))?,
    ))
}

fn create_capture_item(source: &CaptureSource) -> Result<GraphicsCaptureItem, CaptureError> {
    let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
        .map_err(|e| CaptureError::Native(format!("WGC interop factory failed: {e}")))?;

    unsafe {
        match source.kind {
            CaptureSourceKind::Display { monitor_handle, .. }
            | CaptureSourceKind::Area { monitor_handle, .. } => interop
                .CreateForMonitor::<HMONITOR, GraphicsCaptureItem>(HMONITOR(
                    monitor_handle as *mut c_void,
                ))
                .map_err(|e| CaptureError::Native(format!("CreateForMonitor failed: {e}"))),
            CaptureSourceKind::Window { hwnd } => interop
                .CreateForWindow::<HWND, GraphicsCaptureItem>(HWND(hwnd as *mut c_void))
                .map_err(|e| CaptureError::Native(format!("CreateForWindow failed: {e}"))),
        }
    }
}

fn create_staging_texture(
    device: &ID3D11Device,
    width: u32,
    height: u32,
) -> Result<ID3D11Texture2D, CaptureError> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_STAGING,
        BindFlags: 0,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        MiscFlags: 0,
    };
    let mut staging: Option<ID3D11Texture2D> = None;
    unsafe {
        device
            .CreateTexture2D(&desc, None, Some(&mut staging))
            .map_err(|e| CaptureError::Native(format!("CreateTexture2D staging failed: {e}")))?;
    }
    staging.ok_or_else(|| CaptureError::Native("Missing staging texture".into()))
}

/// Runs the dedicated WGC capture + D3D11 staging + Media Foundation H.264 encoding loop.
pub fn run_wgc_capture_loop(
    source: CaptureSource,
    output_path: PathBuf,
    fps: u32,
    prefer_hardware: bool,
    stop_flag: Arc<AtomicBool>,
    metrics: Arc<CaptureLiveMetrics>,
) -> Result<u64, CaptureError> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }

    let result = (|| -> Result<u64, CaptureError> {
        let mut qpc_freq: i64 = 10_000_000;
        unsafe {
            let _ = QueryPerformanceFrequency(&mut qpc_freq);
        }

        let (d3d_device, d3d_context) = create_d3d11_device()?;
        let dxgi_device: IDXGIDevice = d3d_device
            .cast()
            .map_err(|e| CaptureError::Native(format!("Cast IDXGIDevice failed: {e}")))?;
        let winrt_inspectable = unsafe {
            CreateDirect3D11DeviceFromDXGIDevice(&dxgi_device).map_err(|e| {
                CaptureError::Native(format!("CreateDirect3D11DeviceFromDXGIDevice failed: {e}"))
            })?
        };
        let winrt_device: IDirect3DDevice = winrt_inspectable
            .cast()
            .map_err(|e| CaptureError::Native(format!("Cast IDirect3DDevice failed: {e}")))?;

        let item = create_capture_item(&source)?;
        let item_size = item
            .Size()
            .map_err(|e| CaptureError::Native(format!("CaptureItem Size failed: {e}")))?;

        let (crop_x, crop_y, out_w, out_h) = match source.kind {
            CaptureSourceKind::Area { crop, .. } => (
                crop.x.max(0) as u32,
                crop.y.max(0) as u32,
                (crop.width & !1).max(2),
                (crop.height & !1).max(2),
            ),
            _ => (
                0,
                0,
                ((item_size.Width.max(2) as u32) & !1).max(2),
                ((item_size.Height.max(2) as u32) & !1).max(2),
            ),
        };

        let frame_pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &winrt_device,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            item_size,
        )
        .map_err(|e| CaptureError::Native(format!("CreateFreeThreaded failed: {e}")))?;

        let session = frame_pool
            .CreateCaptureSession(&item)
            .map_err(|e| CaptureError::Native(format!("CreateCaptureSession failed: {e}")))?;
        // Hide hardware cursor from captured pixels because RecoRA renders smooth vector cursors!
        let _ = session.SetIsCursorCaptureEnabled(false);
        let _ = session.SetIsBorderRequired(false);
        session
            .StartCapture()
            .map_err(|e| CaptureError::Native(format!("StartCapture failed: {e}")))?;

        let staging = create_staging_texture(&d3d_device, out_w, out_h)?;
        let mut encoder = MfVideoEncoder::new(&output_path, out_w, out_h, fps, prefer_hardware)?;
        let mut nv12_buf = Vec::with_capacity(((out_w * out_h * 3) / 2) as usize);
        let frame_interval = Duration::from_secs_f64(1.0 / (fps.max(15) as f64));
        let mut dropped_frames: u64 = 0;

        while !stop_flag.load(Ordering::Relaxed) {
            if metrics.is_paused.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(16));
                continue;
            }

            match frame_pool.TryGetNextFrame() {
                Ok(frame) => {
                    let surface = frame
                        .Surface()
                        .map_err(|e| CaptureError::Native(format!("Frame Surface failed: {e}")))?;
                    let access: IDirect3DDxgiInterfaceAccess = surface
                        .cast()
                        .map_err(|e| CaptureError::Native(e.to_string()))?;
                    let src_tex: ID3D11Texture2D = unsafe {
                        access
                            .GetInterface()
                            .map_err(|e| CaptureError::Native(e.to_string()))?
                    };

                    let src_box = D3D11_BOX {
                        left: crop_x,
                        top: crop_y,
                        front: 0,
                        right: crop_x + out_w,
                        bottom: crop_y + out_h,
                        back: 1,
                    };

                    unsafe {
                        d3d_context.CopySubresourceRegion(
                            &staging,
                            0,
                            0,
                            0,
                            0,
                            &src_tex,
                            0,
                            Some(&src_box),
                        );

                        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                        if d3d_context
                            .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                            .is_ok()
                        {
                            let row_pitch = mapped.RowPitch as usize;
                            let slice_len = row_pitch * (out_h as usize);
                            let bgra_slice =
                                std::slice::from_raw_parts(mapped.pData as *const u8, slice_len);
                            bgra_to_nv12_bt709(
                                bgra_slice,
                                row_pitch,
                                out_w as usize,
                                out_h as usize,
                                &mut nv12_buf,
                            );
                            d3d_context.Unmap(&staging, 0);

                            let ts = qpc_now_hns(qpc_freq);
                            if encoder.write_nv12_frame(&nv12_buf, ts).is_ok() {
                                metrics.encoded_frames.fetch_add(1, Ordering::Relaxed);
                            } else {
                                dropped_frames += 1;
                            }
                        } else {
                            dropped_frames += 1;
                        }
                    }
                    let _ = frame.Close();
                }
                Err(_) => {
                    std::thread::sleep(frame_interval / 4);
                }
            }
        }

        let _ = session.Close();
        let _ = frame_pool.Close();
        encoder.finalize()?;
        Ok(dropped_frames)
    })();

    unsafe {
        RoUninitialize();
    }
    result
}
