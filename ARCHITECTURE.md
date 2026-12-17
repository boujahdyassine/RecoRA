# RecoRA Architecture & Migration Analysis

## 1. Original Recordly v2.0.0 Analysis
Analyzed from the complete 2,549-file Recordly v2.0.0 source repository:
- **Runtime**: Electron 43 + Chromium renderer + Node.js main process.
- **Frontend**: React 19, HeroUI, Tailwind CSS v4, PixiJS v8 WebGL stage, `dnd-timeline`, WebCodecs / Mediabunny.
- **Native Windows Helpers**: 4 separate C++ executables (`wgc-capture`, `windows-capture`, `cursor-monitor`, `gpu-export-probe`) plus `uiohook-napi`, `ffmpeg-static`, `ffprobe-static`, and `sherpa-onnx-node`.
- **Services Removed in Offline RecoRA**: Supabase authentication, cloud share worker, billing/license gating, live announcements, and legacy disabled Extensions marketplace.

## 2. RecoRA Native Rust Architecture (Windows 10 x64)
- **Single-Process Design**: Eliminates Chromium IPC and 4 helper subprocesses by running WGC, Media Foundation, WASAPI, Win32 cursor monitoring, `wgpu` rendering, and `egui` UI in one lean Rust binary.
- **UI Selection (`egui` + `eframe` + `wgpu`)**: Selected over Slint and Iced for lowest idle RAM, smallest stripped binary size, direct `wgpu` shader integration, and responsive immediate-mode multi-track timeline drawing.
- **Memory & Size Optimization**: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`, blocking `ureq` HTTP client (no heavy async runtime), and PerMonitorV2 Windows 10 DPI manifest.

## 3. Native Windows 10 Dependencies
- `Windows.Graphics.Capture` + Direct3D 11 (`d3d11.dll`, `dxgi.dll`)
- Windows Media Foundation (`mfplat.dll`, `mfreadwrite.dll`, `mf.dll`)
- WASAPI Core Audio (`ole32.dll`, `mmdevapi.dll`)
- DWM & Win32 UI (`dwmapi.dll`, `user32.dll`, `gdi32.dll`, `advapi32.dll`)
- Bundled minimal FFmpeg sidecar (`bin/ffmpeg.exe`, `bin/ffprobe.exe`) fetched automatically in GitHub Actions.
