# Third-Party Notices & Licensing

RecoRA is licensed under the **GNU Affero General Public License v3.0 (AGPL-3.0)** (see `LICENSE`),
preserving the license of the original Recordly project. Each upstream project and third-party crate
retains its original copyright and license notice below.

## Recordly
RecoRA is a native Rust rebuild inspired by and migrating features and project format compatibility
from [Recordly](https://github.com/webadderallorg/Recordly), licensed under the GNU Affero General
Public License v3.0 (AGPL-3.0).

## OpenScreen
Recordly began as a fork of [OpenScreen](https://github.com/siddharthvaddem/openscreen).
Original OpenScreen code is licensed under the MIT License:

> MIT License — Copyright (c) 2025 Siddharth Vaddem
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
> associated documentation files (the "Software"), to deal in the Software without restriction,
> including without limitation the rights to use, copy, modify, merge, publish, distribute,
> sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
> The above copyright notice and this permission notice shall be included in all copies or
> substantial portions of the Software.

## Bundled FFmpeg Sidecar
GitHub Actions release artifacts optionally include pre-built Windows `ffmpeg.exe` and `ffprobe.exe`
binaries from [Gyan.dev FFmpeg Builds](https://www.gyan.dev/ffmpeg/builds/) (FFmpeg Essentials,
licensed under GPLv3 / LGPLv2.1+). Source code for FFmpeg is available at https://ffmpeg.org/.

## Whisper GGML Models (On-Demand Optional Download)
When the user opts to download local caption models inside RecoRA, GGML model weights are fetched
directly from Hugging Face (`ggerganov/whisper.cpp`), derived from OpenAI Whisper (MIT License).

## Primary Rust Crates
- `egui`, `eframe`, `egui_extras` — MIT OR Apache-2.0
- `wgpu`, `bytemuck` — MIT OR Apache-2.0
- `windows` (Microsoft Windows Rust bindings) — MIT OR Apache-2.0
- `serde`, `serde_json`, `thiserror`, `anyhow`, `uuid`, `chrono`, `tracing` — MIT OR Apache-2.0
- `rfd`, `directories`, `image`, `gif`, `color_quant`, `ureq`, `winresource` — MIT OR Apache-2.0
