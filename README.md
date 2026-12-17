# RecoRA — Native Rust Rebuild of Recordly for Windows 10 (x64)

**RecoRA** is a lightweight, offline-first screen recorder and video editor for **Windows 10 64-bit**,
rebuilt from scratch in Rust to reproduce Recordly's recording workflow, multi-track studio editor,
cinematic zoom & cursor effects, and `.recordly` project compatibility without Electron, Chromium,
or cloud bloat.

## Key Highlights

- **Single Native Binary (`RecoRA.exe`)**: Built with `egui` (`eframe`) + `wgpu` (DirectX 12/11),
  delivering low idle RAM, rapid startup, and smooth 60fps timeline interactions.
- **Native Windows 10 Capture Engine**:
  - **Windows Graphics Capture (WGC)** for displays, individual windows (with DWM extended bounds &
    cloaked-window filtering), and custom capture areas.
  - **Windows Media Foundation** hardware-accelerated H.264/MP4 recording with BT.709 NV12 conversion.
  - **WASAPI** system audio loopback & microphone capture with live RMS metering.
  - **120Hz Win32 Cursor Telemetry** capturing position, canonical cursor shapes, and click events.
- **Recordly-Compatible Multi-Track Studio**:
  - Non-destructive clip splitting/speed/trimming with automatic v1 `trimRegions` → `clipRegions` migration.
  - Zoom regions (`1.25x`–`5.0x`) with Recordly/Glide/Smooth/Snappy/Linear easing, connected zoom bridging,
    zoom motion blur, and click-clustered Auto-Zoom.
  - Critically damped spring cursor smoothing, velocity sway, click bounce, per-button click ripples,
    and idle auto-hide.
  - Scene framing (squircle corners, drop shadows, aspect ratios, wallpapers, Windows desktop wallpaper
    import, backdrop blur, crop), Webcam PiP overlay, Text/Arrow/Blur annotations, and Audio overlays.
- **MP4 & Two-Pass GIF Export + Local Auto-Captions**:
  - Hardware-assisted MP4 and two-pass palette-optimized GIF export via the bundled minimal FFmpeg sidecar.
  - On-demand local Whisper GGML model downloads (`whisper-base`, `whisper-small`) plus SRT/WebVTT
    import and sidecar export.
- **100% Offline & Private**: Zero accounts, zero billing prompts, zero cloud telemetry.

## Download Compiled Windows Executable via GitHub Actions (No Local Compiler Needed)

1. Push this repository to GitHub (default branch: `main`).
2. Open the **Actions** tab in your GitHub repository.
3. Click the latest **Build RecoRA (Windows 10 x64)** workflow run (or trigger it manually with **Run workflow**).
4. Under **Artifacts**, download **`RecoRA-Windows10-x64`**.
5. Extract the ZIP archive and launch **`RecoRA.exe`** on Windows 10 64-bit.

## Workspace Structure

- `crates/recora-core` — `.recordly` v2 schema, lossless JSON migration, undo/redo history, settings, shortcuts, and local library index.
- `crates/recora-timeline` — Timeline projection, clip splitting, camera zoom easing/motion blur, and spring cursor physics.
- `crates/recora-capture` — Windows 10 WGC session, Media Foundation H.264 encoder, WASAPI audio loopback/mic, and Win32 cursor monitor.
- `crates/recora-render` — Unified `wgpu` 22 WGSL compositor shaders shared by live preview and export.
- `crates/recora-export` — MP4/GIF export orchestration, bundled FFmpeg sidecar bridge, SRT/VTT captions, and on-demand Whisper model downloader.
- `crates/recora-app` — Native `eframe`/`egui` Windows 10 desktop UI with Dark/Light/System theme support.

## Building Locally on Windows 10 x64 (Optional)

```powershell
rustup target add x86_64-pc-windows-msvc
cargo test --workspace
cargo build --release --bin RecoRA --target x86_64-pc-windows-msvc
```

The optimized binary is written to `target\x86_64-pc-windows-msvc\release\RecoRA.exe`.

## License

RecoRA is distributed under the **GNU Affero General Public License v3.0 (AGPL-3.0)**.
See `LICENSE` and `THIRD_PARTY_NOTICES.md` for complete legal notices and upstream attributions.
