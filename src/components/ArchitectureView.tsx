import React from 'react';
import {Download} from 'lucide-react';

interface ArchitectureViewProps {
  onDownloadZip: () => void;
}

const COMPARISON_ROWS = [
  {
    layer: 'UI Runtime',
    recordly: 'Electron 43 + Chromium + React 19 + HeroUI',
    recora: 'Native egui + eframe + wgpu (DirectX 12 / 11)',
    impact: 'Zero browser engine · ~25–45 MB idle RAM',
  },
  {
    layer: 'Screen Capture',
    recordly: 'External wgc-capture.exe & windows-capture.exe via IPC',
    recora: 'In-process Rust WGC + D3D11 staging ring (windows 0.58)',
    impact: 'Eliminates helper subprocesses & IPC copies',
  },
  {
    layer: 'Video Preview & Export',
    recordly: 'Chromium <video> + WebCodecs + FFmpeg',
    recora: 'Native Media Foundation IMFSourceReader & IMFSinkWriter + native GIF',
    impact: 'Live frame playback + full composited MP4/GIF even without FFmpeg',
  },
  {
    layer: 'Audio Capture',
    recordly: 'C++ WASAPI loopback + separate Electron mic stream',
    recora: 'Unified Rust WASAPI loopback & mic PCM WAV + RMS meter',
    impact: 'Lock-free atomic metering & optional FFmpeg audio muxing',
  },
  {
    layer: 'Cursor Telemetry',
    recordly: 'External cursor-monitor.exe + uiohook-napi native addon',
    recora: '120Hz Win32 GetCursorInfo + vector arrow polygon & click ripples',
    impact: 'Spring smoothing, sway, bounce & crisp vector rendering',
  },
  {
    layer: 'Auto-Captions',
    recordly: 'Bundled sherpa-onnx-node + ONNX Runtime binaries',
    recora: 'On-demand Whisper GGML downloads + SRT/VTT sidecars',
    impact: 'Compact native executable with offline caption workflows',
  },
  {
    layer: 'Accounts & Cloud',
    recordly: 'Supabase Auth, Cloud Share worker, Billing, Announcements',
    recora: '100% offline local desktop app (zero cloud telemetry)',
    impact: 'Instant cold start · Full privacy · AGPL-3.0 clean',
  },
];

const PHASES = [
  {
    num: '01',
    title: 'Recordly v2.0.0 Full Source Analysis',
    detail: 'Audited capture helpers, compositor pipeline, .recordly schema, and AGPL-3.0 notices.',
  },
  {
    num: '02',
    title: 'Core Workspace & .recordly Compatibility',
    detail: 'Built recora-core and recora-timeline with lossless JSON migration, Undo/Redo history, clip splitting, and spring physics.',
  },
  {
    num: '03',
    title: 'Native Windows 10 Capture & Decoder Engine',
    detail: 'Implemented WGC D3D11 capture, BT.709 NV12 conversion, Media Foundation H.264 encoder & IMFSourceReader decoder, WASAPI audio, and 120Hz cursor monitor.',
  },
  {
    num: '04',
    title: 'Compositor & Vector Cursor Renderer',
    detail: 'Built WGSL shaders plus deterministic software frame compositor for smooth gradients, drop shadows, zoom/pan, blur redactions, and vector cursors.',
  },
  {
    num: '05',
    title: 'Standalone MP4/GIF Export & Whisper Captions',
    detail: 'Built frame-by-frame composited MP4/GIF export via Media Foundation + native gif crate, optional FFmpeg audio muxing, and SRT/VTT sidecars.',
  },
  {
    num: '06',
    title: 'Sharp Boxed Native egui Interface',
    detail: 'Crafted architectural boxed Recording HUD, live-decoded Studio Preview, 8-tab Inspector, Multi-Track Timeline, Library grid, and Export Modal.',
  },
  {
    num: '07',
    title: 'GitHub Actions Windows CI & Bundling',
    detail: 'Configured windows-latest workflow with workspace tests, LTO release build, BtbN FFmpeg essentials bundling, and portable ZIP artifact.',
  },
  {
    num: '08',
    title: 'Verification & Packaging Workbench',
    detail: 'Unit-tested timeline/migration/ZIP modules and verified interactive Studio preview and repository export end-to-end.',
  },
];

export const ArchitectureView: React.FC<ArchitectureViewProps> = ({onDownloadZip}) => {
  return (
    <div className="flex-1 overflow-y-auto bg-[#F4F4F5] dark:bg-[#09090B] p-6">
      <div className="max-w-6xl mx-auto space-y-8">
        {/* Header Strip */}
        <div className="flex flex-wrap items-end justify-between gap-4 pb-4 border-b border-zinc-300 dark:border-[#26262C]">
          <div className="space-y-1 max-w-2xl">
            <h1 className="text-lg font-semibold text-zinc-950 dark:text-white">
              <span className="font-mono text-red-500 text-sm mr-2.5">01</span>
              RecoRA Architecture & Migration Parity
            </h1>
            <p className="text-xs text-zinc-600 dark:text-zinc-400">
              Single-binary Rust rebuild of Recordly for Windows 10 64-bit, engineered for low RAM, live Media Foundation preview/export, and automated GitHub Actions packaging.
            </p>
          </div>
          <button
            type="button"
            onClick={onDownloadZip}
            className="inline-flex items-center gap-2 px-4 py-2 text-xs font-mono font-semibold bg-zinc-950 hover:bg-zinc-800 text-white dark:bg-white dark:hover:bg-zinc-200 dark:text-zinc-950 transition-colors whitespace-nowrap"
          >
            <Download className="w-3.5 h-3.5" />
            Export GitHub-Ready ZIP
          </button>
        </div>

        {/* 4 Sharp Boxed Target Specs */}
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 border border-zinc-300 dark:border-[#26262C] bg-white dark:bg-[#111113] divide-y sm:divide-y-0 sm:divide-x divide-zinc-300 dark:divide-[#26262C]">
          {[
            {num: '01', label: 'Release Profile', value: 'LTO Fat · Stripped', sub: 'opt-level=3 · panic=abort'},
            {num: '02', label: 'Capture & Media Stack', value: 'WGC + MF + wgpu', sub: 'D3D11 · WASAPI · Native GIF'},
            {num: '03', label: 'Cargo Workspace', value: '6 Modular Crates', sub: 'Core · Timeline · Capture · Render · Export · App'},
            {num: '04', label: 'License & Privacy', value: 'AGPL-3.0 Offline', sub: 'Zero cloud accounts or telemetry'},
          ].map((item) => (
            <div key={item.label} className="p-4 space-y-1.5">
              <div className="flex items-center gap-2 text-[11px] font-mono text-zinc-500 dark:text-zinc-400">
                <span className="text-red-500 font-semibold">{item.num}</span>
                <span>{item.label}</span>
              </div>
              <div className="text-sm font-semibold text-zinc-950 dark:text-white">
                {item.value}
              </div>
              <div className="text-xs text-zinc-500 dark:text-zinc-400">{item.sub}</div>
            </div>
          ))}
        </div>

        {/* Recordly vs RecoRA Comparison Table */}
        <section className="space-y-3">
          <h2 className="text-sm font-semibold text-zinc-950 dark:text-white">
            <span className="font-mono text-red-500 text-xs mr-2">02</span>
            Recordly v2.0.0 vs RecoRA (Native Rust)
          </h2>
          <div className="overflow-x-auto border border-zinc-300 dark:border-[#26262C] bg-white dark:bg-[#111113]">
            <table className="w-full text-left text-xs border-collapse">
              <thead>
                <tr className="border-b border-zinc-300 dark:border-[#26262C] bg-zinc-50 dark:bg-[#18181B] font-mono text-[11px] text-zinc-500 dark:text-zinc-400">
                  <th className="py-3 px-4 font-semibold">Subsystem</th>
                  <th className="py-3 px-4 font-semibold">Original Recordly (Electron)</th>
                  <th className="py-3 px-4 font-semibold">RecoRA (Windows 10 Rust)</th>
                  <th className="py-3 px-4 font-semibold">Engineering Gain</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-zinc-200 dark:divide-[#26262C]">
                {COMPARISON_ROWS.map((row) => (
                  <tr key={row.layer} className="hover:bg-zinc-50 dark:hover:bg-[#18181B]">
                    <td className="py-3 px-4 font-semibold text-zinc-950 dark:text-white whitespace-nowrap">
                      {row.layer}
                    </td>
                    <td className="py-3 px-4 text-zinc-600 dark:text-zinc-400">{row.recordly}</td>
                    <td className="py-3 px-4 text-zinc-900 dark:text-zinc-200 font-medium">{row.recora}</td>
                    <td className="py-3 px-4 text-zinc-600 dark:text-zinc-400">{row.impact}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        {/* 8-Phase Boxed Features Grid matching Reference Screenshot #5 */}
        <section className="space-y-3">
          <h2 className="text-sm font-semibold text-zinc-950 dark:text-white">
            <span className="font-mono text-red-500 text-xs mr-2">03</span>
            Build & Migration Checklist
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            {PHASES.map((p) => (
              <div
                key={p.num}
                className="p-4 bg-white dark:bg-[#111113] border border-zinc-300 dark:border-[#26262C] space-y-1.5"
              >
                <div className="flex items-center gap-3">
                  <span className="font-mono text-xs font-bold text-red-500 tabular-nums">
                    {p.num}
                  </span>
                  <div className="text-sm font-semibold text-zinc-950 dark:text-white">
                    {p.title}
                  </div>
                </div>
                <p className="text-xs leading-relaxed text-zinc-600 dark:text-zinc-400 pl-7">
                  {p.detail}
                </p>
              </div>
            ))}
          </div>
        </section>
      </div>
    </div>
  );
};
