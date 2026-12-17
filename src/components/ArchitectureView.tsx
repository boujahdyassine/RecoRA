import React from 'react';
import {CheckCircle2, Cpu, Download, HardDrive, Layers, ShieldCheck} from 'lucide-react';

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
    layer: 'Hardware Encoding',
    recordly: 'C++ Media Foundation sink writer + WebCodecs export',
    recora: 'Native Rust Media Foundation H.264 + minimal FFmpeg sidecar',
    impact: 'BT.709 NV12 hardware H.264 + 2-pass palette GIF',
  },
  {
    layer: 'Audio Capture',
    recordly: 'C++ WASAPI loopback + separate Electron mic stream',
    recora: 'Unified Rust WASAPI loopback & mic PCM WAV + RMS meter',
    impact: 'Lock-free atomic metering & zero-drift sync',
  },
  {
    layer: 'Cursor Telemetry',
    recordly: 'External cursor-monitor.exe + uiohook-napi native addon',
    recora: '120Hz Win32 GetCursorInfo + canonical shape & click monitor',
    impact: 'Direct spring smoothing, sway, bounce & ripples',
  },
  {
    layer: 'Auto-Captions',
    recordly: 'Bundled sherpa-onnx-node + ONNX Runtime binaries',
    recora: 'On-demand Whisper GGML downloads + SRT/VTT sidecars',
    impact: 'Keeps RecoRA.exe compact while preserving AI captions',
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
    phase: 'Phase 1',
    title: 'Recordly v2.0.0 Full Source Analysis',
    detail: 'Audited all 2,549 files, C++ Windows capture helpers, PixiJS compositor, .recordly schema, and AGPL-3.0 notices.',
  },
  {
    phase: 'Phase 2',
    title: 'Core Workspace & .recordly Compatibility',
    detail: 'Built recora-core and recora-timeline with lossless JSON migration, Undo/Redo history, clip splitting, and spring physics.',
  },
  {
    phase: 'Phase 3',
    title: 'Native Windows 10 Capture Engine',
    detail: 'Implemented WGC D3D11 capture, BT.709 NV12 conversion, Media Foundation H.264 encoder, WASAPI audio, and 120Hz cursor monitor.',
  },
  {
    phase: 'Phase 4',
    title: 'Unified wgpu GPU Compositor',
    detail: 'Wrote shared WGSL shaders for gradients, squircle frame SDF, drop shadows, zoom pan, radial blur, and cursor rendering.',
  },
  {
    phase: 'Phase 5',
    title: 'Export Pipeline & On-Demand Whisper Captions',
    detail: 'Implemented FFmpeg sidecar locator, MP4 muxer, two-pass palette GIF encoder, SRT/VTT parser, and Whisper GGML downloader.',
  },
  {
    phase: 'Phase 6',
    title: 'Native Windows 10 egui Desktop Interface',
    detail: 'Built Recording HUD, Studio Preview, 8-tab Inspector, Multi-Track Timeline, Library Dashboard, Export Modal, and DPI manifest.',
  },
  {
    phase: 'Phase 7',
    title: 'GitHub Actions Windows CI & Licensing',
    detail: 'Configured windows-latest workflow (cargo test, LTO release build, FFmpeg essentials bundling, artifact upload) and AGPL-3.0 notices.',
  },
  {
    phase: 'Phase 8',
    title: 'Verification & Packaging Workbench',
    detail: 'Unit-tested timeline/migration/ZIP modules and verified interactive Studio preview and repository export end-to-end.',
  },
];

export const ArchitectureView: React.FC<ArchitectureViewProps> = ({onDownloadZip}) => {
  return (
    <div className="flex-1 overflow-y-auto bg-[#F8FAFC] dark:bg-[#0E1015] p-6">
      <div className="max-w-6xl mx-auto space-y-8">
        {/* Top Summary Band */}
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div className="space-y-1 max-w-2xl">
            <h1 className="text-xl font-semibold text-slate-900 dark:text-white">
              RecoRA Architecture & Migration Parity
            </h1>
            <p className="text-sm text-slate-600 dark:text-slate-400">
              Complete single-binary Rust rebuild of Recordly for Windows 10 64-bit, engineered for minimal RAM usage, fast startup, and automated GitHub Actions builds.
            </p>
          </div>
          <button
            type="button"
            onClick={onDownloadZip}
            className="inline-flex items-center gap-2 px-3.5 py-2 text-xs font-medium rounded-md border border-slate-200 dark:border-[#2A3244] bg-white dark:bg-[#161922] text-slate-700 dark:text-slate-200 hover:border-blue-500 transition-colors whitespace-nowrap"
          >
            <Download className="w-3.5 h-3.5" />
            Export GitHub-Ready ZIP
          </button>
        </div>

        {/* 4 Engineering Target Specs */}
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
          {[
            {icon: HardDrive, label: 'Target Release Profile', value: 'LTO Fat · Stripped', sub: 'opt-level=3 · panic=abort'},
            {icon: Cpu, label: 'Capture & GPU Stack', value: 'WGC + D3D11 + wgpu', sub: 'WASAPI · Media Foundation'},
            {icon: Layers, label: 'Cargo Workspace', value: '6 Modular Crates', sub: 'Core · Timeline · Capture · Render · Export · App'},
            {icon: ShieldCheck, label: 'License & Privacy', value: 'AGPL-3.0 Offline', sub: 'Zero cloud accounts or telemetry'},
          ].map((item) => {
            const Icon = item.icon;
            return (
              <div
                key={item.label}
                className="p-4 rounded-lg bg-white dark:bg-[#161922] border border-slate-200 dark:border-[#242B3A] space-y-1.5"
              >
                <div className="flex items-center justify-between text-xs text-slate-500 dark:text-slate-400">
                  <span>{item.label}</span>
                  <Icon className="w-4 h-4 text-blue-500" />
                </div>
                <div className="text-sm font-semibold text-slate-900 dark:text-white">
                  {item.value}
                </div>
                <div className="text-xs text-slate-500 dark:text-slate-400">{item.sub}</div>
              </div>
            );
          })}
        </div>

        {/* Recordly vs RecoRA Comparison Table */}
        <section className="space-y-3">
          <h2 className="text-base font-semibold text-slate-900 dark:text-white">
            Recordly v2.0.0 vs RecoRA (Native Rust)
          </h2>
          <div className="overflow-x-auto rounded-lg border border-slate-200 dark:border-[#242B3A] bg-white dark:bg-[#161922]">
            <table className="w-full text-left text-xs border-collapse">
              <thead>
                <tr className="border-b border-slate-200 dark:border-[#242B3A] text-slate-500 dark:text-slate-400">
                  <th className="py-3 px-4 font-semibold">Subsystem</th>
                  <th className="py-3 px-4 font-semibold">Original Recordly (Electron)</th>
                  <th className="py-3 px-4 font-semibold">RecoRA (Windows 10 Rust)</th>
                  <th className="py-3 px-4 font-semibold">Engineering Gain</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-200 dark:divide-[#242B3A]">
                {COMPARISON_ROWS.map((row) => (
                  <tr key={row.layer} className="hover:bg-slate-50 dark:hover:bg-[#1C212E]">
                    <td className="py-3 px-4 font-semibold text-slate-900 dark:text-white whitespace-nowrap">
                      {row.layer}
                    </td>
                    <td className="py-3 px-4 text-slate-600 dark:text-slate-400">{row.recordly}</td>
                    <td className="py-3 px-4 text-slate-900 dark:text-slate-200 font-medium">{row.recora}</td>
                    <td className="py-3 px-4 text-slate-600 dark:text-slate-400">{row.impact}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        {/* 8-Phase Completion Checklist */}
        <section className="space-y-3">
          <h2 className="text-base font-semibold text-slate-900 dark:text-white">
            8-Phase Migration Checklist
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            {PHASES.map((p) => (
              <div
                key={p.phase}
                className="p-4 rounded-lg bg-white dark:bg-[#161922] border border-slate-200 dark:border-[#242B3A] flex items-start gap-3"
              >
                <CheckCircle2 className="w-4 h-4 text-emerald-500 mt-0.5 shrink-0" />
                <div className="space-y-1">
                  <div className="text-xs font-medium text-slate-500 dark:text-slate-400">
                    {p.phase} · Completed
                  </div>
                  <div className="text-sm font-semibold text-slate-900 dark:text-white">
                    {p.title}
                  </div>
                  <p className="text-xs leading-relaxed text-slate-600 dark:text-slate-400">
                    {p.detail}
                  </p>
                </div>
              </div>
            ))}
          </div>
        </section>
      </div>
    </div>
  );
};
