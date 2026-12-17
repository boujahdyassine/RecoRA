import React, {useCallback, useEffect, useMemo, useRef, useState} from 'react';
import {
  Camera,
  Captions,
  Circle,
  Download,
  Film,
  Layers,
  Mic,
  Monitor,
  MousePointer2,
  Pause,
  Play,
  Plus,
  Redo2,
  Scissors,
  Sparkles,
  Square,
  Sun,
  Moon,
  Undo2,
  Volume2,
  X,
  ZoomIn,
} from 'lucide-react';
import {
  AspectRatio,
  CursorClickStyle,
  ExportFormat,
  ExportQuality,
  StudioState,
  WALLPAPER_PRESETS,
  WebcamShape,
  ZOOM_DEPTH_SCALES,
  ZoomTransitionEasing,
  estimateExportSizeMB,
  evaluateCameraAt,
  evaluateDemoCursorAt,
  formatSrt,
  splitClipAt,
  totalOutputDurationMs,
} from '../utils/recordlyEngine';

type InspectorTab = 'scene' | 'cursor' | 'zoom' | 'webcam' | 'annotate' | 'captions';

interface StudioViewProps {
  state: StudioState;
  onChangeState: (next: StudioState, recordUndo?: boolean) => void;
  canUndo: boolean;
  canRedo: boolean;
  onUndo: () => void;
  onRedo: () => void;
  isDark: boolean;
  onToggleTheme: () => void;
}

function formatTimecode(ms: number): string {
  const total = Math.max(0, Math.floor(ms));
  const mins = Math.floor(total / 60000);
  const secs = Math.floor((total % 60000) / 1000);
  const tenths = Math.floor((total % 1000) / 100);
  return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}.${tenths}`;
}

export const StudioView: React.FC<StudioViewProps> = ({
  state,
  onChangeState,
  canUndo,
  canRedo,
  onUndo,
  onRedo,
  isDark,
  onToggleTheme,
}) => {
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>('scene');
  const [playheadMs, setPlayheadMs] = useState<number>(3600);
  const [isPlaying, setIsPlaying] = useState<boolean>(false);
  const [selectedZoomId, setSelectedZoomId] = useState<string>(state.zoomRegions[0]?.id ?? '');
  const [showRecorderHud, setShowRecorderHud] = useState<boolean>(false);
  const [showExportModal, setShowExportModal] = useState<boolean>(false);

  // Recorder HUD simulator state
  const [recSource, setRecSource] = useState<'display' | 'window' | 'area'>('display');
  const [recFps, setRecFps] = useState<30 | 60 | 120>(60);
  const [recSysAudio, setRecSysAudio] = useState<boolean>(true);
  const [recMic, setRecMic] = useState<boolean>(false);
  const [isSimRecording, setIsSimRecording] = useState<boolean>(false);
  const [simRecMs, setSimRecMs] = useState<number>(0);

  // Export modal state
  const [exportFormat, setExportFormat] = useState<ExportFormat>('mp4');
  const [exportQuality, setExportQuality] = useState<ExportQuality>('high');
  const [exportRes, setExportRes] = useState<'720p' | '1080p' | '1440p' | '4K'>('1080p');
  const [exportFps, setExportFps] = useState<15 | 30 | 60>(60);
  const [exportSrtSidecar, setExportSrtSidecar] = useState<boolean>(true);
  const [statusNotice, setStatusNotice] = useState<string | null>(null);

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const timelineRef = useRef<HTMLDivElement | null>(null);
  const isScrubbingRef = useRef<boolean>(false);

  const totalMs = useMemo(() => Math.max(1000, totalOutputDurationMs(state.clipRegions, 16000)), [state.clipRegions]);
  const camera = useMemo(() => evaluateCameraAt(state, playheadMs), [state, playheadMs]);
  const cursor = useMemo(() => evaluateDemoCursorAt(playheadMs, totalMs), [playheadMs, totalMs]);

  const showToast = useCallback((msg: string) => {
    setStatusNotice(msg);
  }, []);

  useEffect(() => {
    if (!statusNotice) return;
    const t = window.setTimeout(() => setStatusNotice(null), 3200);
    return () => window.clearTimeout(t);
  }, [statusNotice]);

  // Playback loop
  useEffect(() => {
    if (!isPlaying) return;
    let raf = 0;
    let last = performance.now();
    const tick = (now: number) => {
      const dt = now - last;
      last = now;
      setPlayheadMs((prev) => {
        const next = prev + dt;
        return next >= totalMs ? 0 : next;
      });
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [isPlaying, totalMs]);

  // Simulated Recorder HUD timer
  useEffect(() => {
    if (!isSimRecording) return;
    const id = window.setInterval(() => setSimRecMs((m) => m + 100), 100);
    return () => window.clearInterval(id);
  }, [isSimRecording]);

  // Render live compositor canvas mirroring RecoRA's wgpu WGSL shader
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;
    ctx.clearRect(0, 0, w, h);

    // 1. Background wallpaper gradient
    const wp = WALLPAPER_PRESETS.find((p) => p.id === state.wallpaperId) ?? WALLPAPER_PRESETS[0];
    const grad = ctx.createLinearGradient(0, 0, w, h);
    grad.addColorStop(0, wp.colorA);
    grad.addColorStop(1, wp.colorB);
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, w, h);

    // Subtle geometric studio grid texture on wallpaper
    ctx.save();
    ctx.strokeStyle = 'rgba(255,255,255,0.06)';
    ctx.lineWidth = 1;
    for (let gx = 48; gx < w; gx += 48) {
      ctx.beginPath();
      ctx.moveTo(gx, 0);
      ctx.lineTo(gx, h);
      ctx.stroke();
    }
    ctx.restore();

    // 2. Padded video frame rect with multi-layer drop shadow
    const padX = (state.padding / 100) * w;
    const padY = (state.padding / 100) * h;
    const fx = padX;
    const fy = padY;
    const fw = Math.max(120, w - padX * 2);
    const fh = Math.max(80, h - padY * 2);
    const rad = Math.min(state.borderRadius, fw * 0.2, fh * 0.2);

    const roundedPath = (x: number, y: number, rw: number, rh: number, r: number) => {
      ctx.beginPath();
      ctx.moveTo(x + r, y);
      ctx.lineTo(x + rw - r, y);
      ctx.quadraticCurveTo(x + rw, y, x + rw, y + r);
      ctx.lineTo(x + rw, y + rh - r);
      ctx.quadraticCurveTo(x + rw, y + rh, x + rw - r, y + rh);
      ctx.lineTo(x + r, y + rh);
      ctx.quadraticCurveTo(x, y + rh, x, y + rh - r);
      ctx.lineTo(x, y + r);
      ctx.quadraticCurveTo(x, y, x + r, y);
      ctx.closePath();
    };

    if (state.shadowIntensity > 0.01) {
      ctx.save();
      ctx.shadowColor = `rgba(0,0,0,${(state.shadowIntensity * 0.65).toFixed(2)})`;
      ctx.shadowBlur = 32 * state.shadowIntensity + 8;
      ctx.shadowOffsetY = 14 * state.shadowIntensity;
      roundedPath(fx, fy, fw, fh, rad);
      ctx.fillStyle = '#0F172A';
      ctx.fill();
      ctx.restore();
    }

    // 3. Clipped video content with live spring camera zoom/pan
    ctx.save();
    roundedPath(fx, fy, fw, fh, rad);
    ctx.clip();

    const pivotX = fx + camera.focusX * fw;
    const pivotY = fy + camera.focusY * fh;
    ctx.translate(pivotX, pivotY);
    ctx.scale(camera.scale, camera.scale);
    ctx.translate(-pivotX, -pivotY);

    // Simulated Windows 10 captured desktop & IDE window
    ctx.fillStyle = '#0F131C';
    ctx.fillRect(fx, fy, fw, fh);

    // Simulated app titlebar
    ctx.fillStyle = '#181E2C';
    ctx.fillRect(fx, fy, fw, 32);
    ctx.fillStyle = '#94A3B8';
    ctx.font = '500 11px "DM Sans", sans-serif';
    ctx.fillText('Windows 10 Capture — crates/recora-capture/src/wgc.rs', fx + 14, fy + 20);

    // Simulated left sidebar + code lines inside captured window
    ctx.fillStyle = '#131824';
    ctx.fillRect(fx, fy + 32, fw * 0.22, fh - 32);
    const codeLines = [
      'let frame_pool = Direct3D11CaptureFramePool::CreateFreeThreaded(',
      '    &winrt_device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size',
      ')?;',
      'session.SetIsCursorCaptureEnabled(false)?;',
      'session.StartCapture()?;',
      'bgra_to_nv12_bt709(bgra_slice, row_pitch, out_w, out_h, &mut nv12_buf);',
      'encoder.write_nv12_frame(&nv12_buf, qpc_now_hns(qpc_freq))?;',
    ];
    ctx.font = '500 12px "JetBrains Mono", monospace';
    codeLines.forEach((line, idx) => {
      const ly = fy + 66 + idx * 24;
      ctx.fillStyle = '#475569';
      ctx.fillText(String(idx + 1).padStart(2, ' '), fx + fw * 0.25, ly);
      ctx.fillStyle = idx === 3 || idx === 5 ? '#60A5FA' : '#CBD5E1';
      ctx.fillText(line, fx + fw * 0.29, ly);
    });

    // Simulated interactive callout card inside captured app
    const cardX = fx + fw * 0.52;
    const cardY = fy + fh * 0.36;
    ctx.fillStyle = '#1E293B';
    roundedPath(cardX, cardY, fw * 0.36, fh * 0.28, 10);
    ctx.fill();
    ctx.strokeStyle = 'rgba(59,130,246,0.5)';
    ctx.lineWidth = 1.5;
    ctx.stroke();
    ctx.fillStyle = '#F8FAFC';
    ctx.font = '600 13px "DM Sans", sans-serif';
    ctx.fillText('Media Foundation H.264', cardX + 16, cardY + 28);
    ctx.fillStyle = '#94A3B8';
    ctx.font = '400 11px "JetBrains Mono", monospace';
    ctx.fillText('1920x1080 · 60 FPS · BT.709 NV12', cardX + 16, cardY + 50);

    // 4. Active Annotations inside video frame
    for (const ann of state.annotationRegions) {
      if (playheadMs < ann.startMs || playheadMs > ann.endMs) continue;
      const ax = fx + (ann.x / 100) * fw;
      const ay = fy + (ann.y / 100) * fh;
      const aw = (ann.width / 100) * fw;
      const ah = (ann.height / 100) * fh;
      if (ann.type === 'blur') {
        ctx.fillStyle = 'rgba(15,23,42,0.88)';
        roundedPath(ax - aw / 2, ay - ah / 2, aw, ah, 8);
        ctx.fill();
      } else {
        ctx.fillStyle = 'rgba(37,99,235,0.92)';
        roundedPath(ax - aw / 2, ay - ah / 2, aw, ah, 8);
        ctx.fill();
        ctx.fillStyle = '#FFFFFF';
        ctx.font = '600 12px "DM Sans", sans-serif';
        ctx.textAlign = 'center';
        ctx.fillText(ann.text, ax, ay + 4);
        ctx.textAlign = 'left';
      }
    }

    // 5. Smoothed cursor + click ripple
    if (state.showCursor) {
      if (cursor.clickProgress !== null && state.cursorClickStyle !== 'none') {
        const r = 10 + cursor.clickProgress * 34;
        const alpha = (1 - cursor.clickProgress) * 0.85;
        ctx.beginPath();
        ctx.arc(fx + cursor.clickX * fw, fy + cursor.clickY * fh, r, 0, Math.PI * 2);
        ctx.strokeStyle = `rgba(59,130,246,${alpha.toFixed(2)})`;
        ctx.lineWidth = 3;
        ctx.stroke();
      }
      const cx = fx + cursor.x * fw;
      const cy = fy + cursor.y * fh;
      const cScale = state.cursorSize * 3.8;
      ctx.save();
      ctx.translate(cx, cy);
      ctx.rotate(state.cursorSway * 0.14);
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.lineTo(0, cScale * 1.45);
      ctx.lineTo(cScale * 0.42, cScale * 1.08);
      ctx.lineTo(cScale * 1.05, cScale * 1.08);
      ctx.closePath();
      ctx.fillStyle = '#FFFFFF';
      ctx.fill();
      ctx.strokeStyle = '#0F172A';
      ctx.lineWidth = 1.6;
      ctx.stroke();
      ctx.restore();
    }

    ctx.restore(); // end video clip

    // Crisp hairline border on video frame
    roundedPath(fx, fy, fw, fh, rad);
    ctx.strokeStyle = 'rgba(255,255,255,0.16)';
    ctx.lineWidth = 1;
    ctx.stroke();

    // 6. Webcam PiP overlay
    if (state.webcamEnabled) {
      const pipSize = (state.webcamSize / 100) * h * 0.36;
      const margin = 22;
      const px = w - margin - pipSize;
      const py = h - margin - pipSize;
      const pipRad =
        state.webcamShape === 'circle'
          ? pipSize / 2
          : state.webcamShape === 'squircle'
            ? Math.min(state.webcamRoundness, pipSize * 0.42)
            : 6;

      ctx.save();
      roundedPath(px, py, pipSize, pipSize, pipRad);
      ctx.clip();
      const wGrad = ctx.createLinearGradient(px, py, px + pipSize, py + pipSize);
      wGrad.addColorStop(0, '#334155');
      wGrad.addColorStop(1, '#1E293B');
      ctx.fillStyle = wGrad;
      ctx.fillRect(px, py, pipSize, pipSize);
      // Clean silhouette avatar inside webcam frame
      ctx.fillStyle = '#94A3B8';
      ctx.beginPath();
      ctx.arc(px + pipSize / 2, py + pipSize * 0.38, pipSize * 0.19, 0, Math.PI * 2);
      ctx.fill();
      ctx.beginPath();
      ctx.arc(px + pipSize / 2, py + pipSize * 0.96, pipSize * 0.36, Math.PI, 0);
      ctx.fill();
      ctx.restore();

      roundedPath(px, py, pipSize, pipSize, pipRad);
      ctx.strokeStyle = 'rgba(255,255,255,0.5)';
      ctx.lineWidth = 2;
      ctx.stroke();
    }

    // 7. Styled Captions
    if (state.captionsEnabled) {
      const cue = state.autoCaptions.find((c) => playheadMs >= c.startMs && playheadMs <= c.endMs);
      if (cue) {
        const fontPx = Math.max(13, Math.min(24, state.captionFontSize * 0.62));
        ctx.font = `600 ${fontPx}px "DM Sans", sans-serif`;
        const textW = ctx.measureText(cue.text).width;
        const boxW = textW + 28;
        const boxH = fontPx + 16;
        const bx = (w - boxW) / 2;
        const by = h - boxH - 18;
        ctx.fillStyle = 'rgba(10,12,18,0.84)';
        roundedPath(bx, by, boxW, boxH, 8);
        ctx.fill();
        ctx.fillStyle = '#FFFFFF';
        ctx.textAlign = 'center';
        ctx.fillText(cue.text, w / 2, by + boxH - 11);
        ctx.textAlign = 'left';
      }
    }
  }, [state, playheadMs, camera, cursor]);

  const scrubTimelineAtClientX = useCallback(
    (clientX: number) => {
      const el = timelineRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      const frac = Math.max(0, Math.min(1, (clientX - rect.left) / Math.max(1, rect.width)));
      setPlayheadMs(frac * totalMs);
    },
    [totalMs],
  );

  const handleSplitClip = () => {
    const nextId = `clip-${state.clipRegions.length + 1}`;
    const updated = splitClipAt(state.clipRegions, playheadMs, nextId);
    if (!updated) {
      showToast('Move playhead away from clip edge to split');
      return;
    }
    onChangeState({...state, clipRegions: updated}, true);
    showToast(`Split clip into ${updated.length} segments`);
  };

  const handleAddZoom = () => {
    const id = `zoom-${state.zoomRegions.length + 1}`;
    const nextZoom = {
      id,
      startMs: playheadMs,
      endMs: Math.min(totalMs, playheadMs + 2600),
      depth: 3 as const,
      focus: {cx: 0.5, cy: 0.5},
    };
    onChangeState({...state, zoomRegions: [...state.zoomRegions, nextZoom]}, true);
    setSelectedZoomId(id);
    setInspectorTab('zoom');
    showToast(`Added ${id} (1.8x) at ${formatTimecode(playheadMs)}`);
  };

  const handleExportSrtDownload = () => {
    const srt = formatSrt(state.autoCaptions);
    const blob = new Blob([srt], {type: 'text/plain;charset=utf-8'});
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'RecoRA_captions.srt';
    a.click();
    URL.revokeObjectURL(url);
    showToast('Downloaded SRT caption sidecar');
  };

  const handleExportProjectJson = () => {
    const payload = {
      version: 2,
      videoPath: 'C:\\Users\\Demo\\Videos\\RecoRA\\capture.mp4',
      editor: state,
    };
    const blob = new Blob([JSON.stringify(payload, null, 2)], {type: 'application/json'});
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'studio_project.recordly';
    a.click();
    URL.revokeObjectURL(url);
    showToast('Exported compatible .recordly v2 project');
  };

  const selectedZoom = state.zoomRegions.find((z) => z.id === selectedZoomId) ?? state.zoomRegions[0];
  const resDims: Record<typeof exportRes, [number, number]> = {
    '720p': [1280, 720],
    '1080p': [1920, 1080],
    '1440p': [2560, 1440],
    '4K': [3840, 2160],
  };
  const estimatedMB = estimateExportSizeMB(
    exportFormat,
    exportQuality,
    resDims[exportRes][0],
    resDims[exportRes][1],
    exportFps,
    totalMs,
  );

  return (
    <div className="flex flex-col flex-1 min-h-0">
      {/* Studio Workspace Sub-Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-3 px-5 py-2.5 bg-white dark:bg-[#161922] border-b border-slate-200 dark:border-[#242B3A]">
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setShowRecorderHud(true)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-md bg-red-600 hover:bg-red-700 text-white transition-colors whitespace-nowrap shrink-0"
          >
            <Circle className="w-3.5 h-3.5 fill-current" />
            Record HUD
          </button>
          <div className="h-4 w-px bg-slate-200 dark:bg-[#242B3A] mx-1" />
          <button
            type="button"
            onClick={onUndo}
            disabled={!canUndo}
            aria-label="Undo"
            className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-medium rounded-md text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-[#1F2430] disabled:opacity-40 transition-colors whitespace-nowrap shrink-0"
          >
            <Undo2 className="w-3.5 h-3.5" />
            Undo
          </button>
          <button
            type="button"
            onClick={onRedo}
            disabled={!canRedo}
            aria-label="Redo"
            className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-medium rounded-md text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-[#1F2430] disabled:opacity-40 transition-colors whitespace-nowrap shrink-0"
          >
            <Redo2 className="w-3.5 h-3.5" />
            Redo
          </button>
          {statusNotice && (
            <span className="ml-2 text-xs text-blue-600 dark:text-blue-400 font-medium">
              {statusNotice}
            </span>
          )}
        </div>

        <div className="flex items-center gap-3">
          <span className="text-xs font-mono tabular-nums text-slate-500 dark:text-slate-400">
            {formatTimecode(playheadMs)} / {formatTimecode(totalMs)} · Zoom {camera.scale.toFixed(2)}x
          </span>
          <button
            type="button"
            onClick={onToggleTheme}
            aria-label={isDark ? 'Switch to light theme' : 'Switch to dark theme'}
            className="inline-flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-medium rounded-md border border-slate-200 dark:border-[#2A3244] text-slate-700 dark:text-slate-200 hover:bg-slate-100 dark:hover:bg-[#1F2430] transition-colors whitespace-nowrap shrink-0"
          >
            {isDark ? <Sun className="w-3.5 h-3.5" /> : <Moon className="w-3.5 h-3.5" />}
            {isDark ? 'Light' : 'Dark'}
          </button>
          <button
            type="button"
            onClick={() => setShowExportModal(true)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-md bg-slate-900 dark:bg-[#1F2430] hover:bg-slate-800 dark:hover:bg-[#2A3244] text-white border border-slate-700/40 transition-colors whitespace-nowrap shrink-0"
          >
            <Download className="w-3.5 h-3.5" />
            Export Media
          </button>
        </div>
      </div>

      {/* Main Split: Live GPU Preview Canvas + Right Tabbed Inspector */}
      <div className="flex-1 grid grid-cols-1 lg:grid-cols-[1fr_340px] min-h-0">
        {/* Left: Live Compositor Preview Stage */}
        <div className="flex flex-col items-center justify-center p-5 bg-[#F1F5F9] dark:bg-[#0E1015] min-h-[340px]">
          <div className="w-full max-w-[820px]">
            <canvas
              ref={canvasRef}
              width={960}
              height={540}
              data-testid="studio-preview-canvas"
              className="w-full aspect-video rounded-lg border border-slate-200 dark:border-[#242B3A] shadow-sm block"
            />
            <div className="mt-3 flex items-center justify-between text-xs text-slate-500 dark:text-slate-400">
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => setIsPlaying((p) => !p)}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white dark:bg-[#161922] border border-slate-200 dark:border-[#242B3A] text-slate-800 dark:text-slate-100 font-medium hover:border-blue-500 transition-colors"
                >
                  {isPlaying ? <Pause className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
                  {isPlaying ? 'Pause' : 'Play'}
                </button>
                <button
                  type="button"
                  onClick={handleSplitClip}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-white dark:bg-[#161922] border border-slate-200 dark:border-[#242B3A] text-slate-700 dark:text-slate-200 hover:border-blue-500 transition-colors"
                >
                  <Scissors className="w-3.5 h-3.5" />
                  Split Clip
                </button>
                <button
                  type="button"
                  onClick={handleAddZoom}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-md bg-white dark:bg-[#161922] border border-slate-200 dark:border-[#242B3A] text-slate-700 dark:text-slate-200 hover:border-blue-500 transition-colors"
                >
                  <ZoomIn className="w-3.5 h-3.5" />
                  Add Zoom
                </button>
              </div>
              <span className="font-mono tabular-nums">
                {state.aspectRatio} · wgpu WGSL parity preview
              </span>
            </div>
          </div>
        </div>

        {/* Right: Tabbed Studio Inspector */}
        <aside className="flex flex-col bg-white dark:bg-[#161922] border-t lg:border-t-0 lg:border-l border-slate-200 dark:border-[#242B3A] min-h-0">
          <div className="grid grid-cols-3 gap-1 p-2 border-b border-slate-200 dark:border-[#242B3A]" role="tablist">
            {(
              [
                ['scene', 'Scene', Layers],
                ['cursor', 'Cursor', MousePointer2],
                ['zoom', 'Zoom', ZoomIn],
                ['webcam', 'Webcam', Camera],
                ['annotate', 'Annotate', Sparkles],
                ['captions', 'Captions', Captions],
              ] as const
            ).map(([id, label, Icon]) => {
              const active = inspectorTab === id;
              return (
                <button
                  key={id}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setInspectorTab(id)}
                  className={`inline-flex items-center justify-center gap-1.5 px-2 py-1.5 text-xs font-medium rounded-md transition-colors whitespace-nowrap ${
                    active
                      ? 'bg-blue-600 text-white'
                      : 'text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-[#1F2430]'
                  }`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  {label}
                </button>
              );
            })}
          </div>

          <div className="flex-1 overflow-y-auto p-4 space-y-5 text-sm">
            {inspectorTab === 'scene' && (
              <>
                <div>
                  <label className="block text-xs font-semibold text-slate-500 dark:text-slate-400 mb-2">
                    Aspect Ratio
                  </label>
                  <div className="grid grid-cols-3 gap-1.5">
                    {(['16:9', '9:16', '1:1', '4:3', '4:5', 'auto'] as AspectRatio[]).map((ratio) => (
                      <button
                        key={ratio}
                        type="button"
                        onClick={() => onChangeState({...state, aspectRatio: ratio}, true)}
                        className={`px-2 py-1.5 text-xs font-mono rounded-md border transition-colors ${
                          state.aspectRatio === ratio
                            ? 'bg-blue-600 text-white border-blue-600'
                            : 'bg-slate-50 dark:bg-[#1F2430] border-slate-200 dark:border-[#2A3244] text-slate-700 dark:text-slate-200'
                        }`}
                      >
                        {ratio}
                      </button>
                    ))}
                  </div>
                </div>

                <div>
                  <label className="block text-xs font-semibold text-slate-500 dark:text-slate-400 mb-2">
                    Wallpaper Preset
                  </label>
                  <div className="grid grid-cols-2 gap-2">
                    {WALLPAPER_PRESETS.map((wp) => {
                      const active = state.wallpaperId === wp.id;
                      return (
                        <button
                          key={wp.id}
                          type="button"
                          onClick={() => onChangeState({...state, wallpaperId: wp.id}, true)}
                          className={`flex items-center gap-2 p-2 rounded-md border text-left text-xs transition-colors ${
                            active
                              ? 'border-blue-600 bg-blue-50/50 dark:bg-blue-950/30 text-slate-900 dark:text-white'
                              : 'border-slate-200 dark:border-[#2A3244] text-slate-700 dark:text-slate-300 hover:border-slate-400'
                          }`}
                        >
                          <span
                            className="w-5 h-5 rounded shrink-0 border border-white/20"
                            style={{background: `linear-gradient(135deg, ${wp.colorA}, ${wp.colorB})`}}
                          />
                          <span className="truncate">{wp.label}</span>
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div className="space-y-3">
                  <SliderRow
                    label="Frame Padding"
                    value={state.padding}
                    min={0}
                    max={24}
                    step={1}
                    suffix="%"
                    onChange={(v) => onChangeState({...state, padding: v}, false)}
                  />
                  <SliderRow
                    label="Squircle Radius"
                    value={state.borderRadius}
                    min={0}
                    max={36}
                    step={1}
                    suffix="px"
                    onChange={(v) => onChangeState({...state, borderRadius: v}, false)}
                  />
                  <SliderRow
                    label="Drop Shadow"
                    value={Math.round(state.shadowIntensity * 100)}
                    min={0}
                    max={100}
                    step={5}
                    suffix="%"
                    onChange={(v) => onChangeState({...state, shadowIntensity: v / 100}, false)}
                  />
                </div>
              </>
            )}

            {inspectorTab === 'cursor' && (
              <div className="space-y-4">
                <label className="flex items-center justify-between text-xs font-medium text-slate-700 dark:text-slate-200">
                  <span>Show Smoothed Vector Cursor</span>
                  <input
                    type="checkbox"
                    checked={state.showCursor}
                    onChange={(e) => onChangeState({...state, showCursor: e.target.checked}, true)}
                    className="accent-blue-600 w-4 h-4"
                  />
                </label>
                <SliderRow
                  label="Cursor Scale"
                  value={state.cursorSize}
                  min={1}
                  max={5}
                  step={0.2}
                  suffix="x"
                  onChange={(v) => onChangeState({...state, cursorSize: v}, false)}
                />
                <SliderRow
                  label="Spring Smoothing"
                  value={Math.round(state.cursorSmoothing * 100)}
                  min={0}
                  max={100}
                  step={1}
                  suffix="%"
                  onChange={(v) => onChangeState({...state, cursorSmoothing: v / 100}, false)}
                />
                <SliderRow
                  label="Velocity Sway"
                  value={state.cursorSway}
                  min={0}
                  max={1.5}
                  step={0.1}
                  suffix=""
                  onChange={(v) => onChangeState({...state, cursorSway: v}, false)}
                />
                <div>
                  <label className="block text-xs font-semibold text-slate-500 dark:text-slate-400 mb-2">
                    Click Ripple Style
                  </label>
                  <div className="grid grid-cols-3 gap-1.5">
                    {(['none', 'ring', 'pulse', 'ripple', 'spotlight'] as CursorClickStyle[]).map((style) => (
                      <button
                        key={style}
                        type="button"
                        onClick={() => onChangeState({...state, cursorClickStyle: style}, true)}
                        className={`px-2 py-1.5 text-xs capitalize rounded-md border ${
                          state.cursorClickStyle === style
                            ? 'bg-blue-600 text-white border-blue-600'
                            : 'bg-slate-50 dark:bg-[#1F2430] border-slate-200 dark:border-[#2A3244] text-slate-700 dark:text-slate-200'
                        }`}
                      >
                        {style}
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            )}

            {inspectorTab === 'zoom' && (
              <div className="space-y-4">
                <div>
                  <label className="block text-xs font-semibold text-slate-500 dark:text-slate-400 mb-2">
                    Transition Easing Curve
                  </label>
                  <div className="grid grid-cols-3 gap-1.5">
                    {(['recordly', 'glide', 'smooth', 'snappy', 'linear'] as ZoomTransitionEasing[]).map((e) => (
                      <button
                        key={e}
                        type="button"
                        onClick={() => onChangeState({...state, zoomEasing: e}, true)}
                        className={`px-2 py-1.5 text-xs capitalize rounded-md border ${
                          state.zoomEasing === e
                            ? 'bg-blue-600 text-white border-blue-600'
                            : 'bg-slate-50 dark:bg-[#1F2430] border-slate-200 dark:border-[#2A3244] text-slate-700 dark:text-slate-200'
                        }`}
                      >
                        {e}
                      </button>
                    ))}
                  </div>
                </div>

                {selectedZoom && (
                  <div className="pt-3 border-t border-slate-200 dark:border-[#242B3A] space-y-3">
                    <div className="flex items-center justify-between text-xs">
                      <span className="font-semibold text-slate-700 dark:text-slate-200">
                        Active Region: {selectedZoom.id}
                      </span>
                      <span className="font-mono text-slate-500">
                        {ZOOM_DEPTH_SCALES[selectedZoom.depth]}x
                      </span>
                    </div>
                    <div className="grid grid-cols-5 gap-1">
                      {([1, 2, 3, 4, 5] as const).map((depth) => (
                        <button
                          key={depth}
                          type="button"
                          onClick={() => {
                            const updated = state.zoomRegions.map((z) =>
                              z.id === selectedZoom.id ? {...z, depth} : z,
                            );
                            onChangeState({...state, zoomRegions: updated}, true);
                          }}
                          className={`py-1 text-xs font-mono rounded border ${
                            selectedZoom.depth === depth
                              ? 'bg-blue-600 text-white border-blue-600'
                              : 'bg-slate-50 dark:bg-[#1F2430] border-slate-200 dark:border-[#2A3244]'
                          }`}
                        >
                          {ZOOM_DEPTH_SCALES[depth]}x
                        </button>
                      ))}
                    </div>
                    <SliderRow
                      label="Focus X"
                      value={Math.round(selectedZoom.focus.cx * 100)}
                      min={10}
                      max={90}
                      step={1}
                      suffix="%"
                      onChange={(v) => {
                        const updated = state.zoomRegions.map((z) =>
                          z.id === selectedZoom.id ? {...z, focus: {...z.focus, cx: v / 100}} : z,
                        );
                        onChangeState({...state, zoomRegions: updated}, false);
                      }}
                    />
                    <SliderRow
                      label="Focus Y"
                      value={Math.round(selectedZoom.focus.cy * 100)}
                      min={10}
                      max={90}
                      step={1}
                      suffix="%"
                      onChange={(v) => {
                        const updated = state.zoomRegions.map((z) =>
                          z.id === selectedZoom.id ? {...z, focus: {...z.focus, cy: v / 100}} : z,
                        );
                        onChangeState({...state, zoomRegions: updated}, false);
                      }}
                    />
                  </div>
                )}
              </div>
            )}

            {inspectorTab === 'webcam' && (
              <div className="space-y-4">
                <label className="flex items-center justify-between text-xs font-medium text-slate-700 dark:text-slate-200">
                  <span>Enable Webcam PiP Overlay</span>
                  <input
                    type="checkbox"
                    checked={state.webcamEnabled}
                    onChange={(e) => onChangeState({...state, webcamEnabled: e.target.checked}, true)}
                    className="accent-blue-600 w-4 h-4"
                  />
                </label>
                <div className="grid grid-cols-3 gap-1.5">
                  {(['circle', 'squircle', 'rectangle'] as WebcamShape[]).map((shape) => (
                    <button
                      key={shape}
                      type="button"
                      onClick={() => onChangeState({...state, webcamShape: shape}, true)}
                      className={`px-2 py-1.5 text-xs capitalize rounded-md border ${
                        state.webcamShape === shape
                          ? 'bg-blue-600 text-white border-blue-600'
                          : 'bg-slate-50 dark:bg-[#1F2430] border-slate-200 dark:border-[#2A3244]'
                      }`}
                    >
                      {shape}
                    </button>
                  ))}
                </div>
                <SliderRow
                  label="Overlay Size"
                  value={state.webcamSize}
                  min={24}
                  max={72}
                  step={2}
                  suffix="%"
                  onChange={(v) => onChangeState({...state, webcamSize: v}, false)}
                />
              </div>
            )}

            {inspectorTab === 'annotate' && (
              <div className="space-y-3">
                <div className="flex gap-2">
                  <button
                    type="button"
                    onClick={() => {
                      const next = {
                        id: `ann-${state.annotationRegions.length + 1}`,
                        startMs: playheadMs,
                        endMs: Math.min(totalMs, playheadMs + 3000),
                        type: 'text' as const,
                        text: 'Rust Native Layer',
                        x: 50,
                        y: 26,
                        width: 30,
                        height: 11,
                      };
                      onChangeState({...state, annotationRegions: [...state.annotationRegions, next]}, true);
                    }}
                    className="flex-1 inline-flex items-center justify-center gap-1 px-2.5 py-1.5 text-xs font-medium rounded-md bg-blue-600 text-white hover:bg-blue-700"
                  >
                    <Plus className="w-3.5 h-3.5" />
                    Text Callout
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      const next = {
                        id: `blur-${state.annotationRegions.length + 1}`,
                        startMs: playheadMs,
                        endMs: Math.min(totalMs, playheadMs + 3500),
                        type: 'blur' as const,
                        text: 'Redact',
                        x: 45,
                        y: 58,
                        width: 26,
                        height: 14,
                      };
                      onChangeState({...state, annotationRegions: [...state.annotationRegions, next]}, true);
                    }}
                    className="flex-1 inline-flex items-center justify-center gap-1 px-2.5 py-1.5 text-xs font-medium rounded-md border border-slate-200 dark:border-[#2A3244] hover:border-blue-500"
                  >
                    <Plus className="w-3.5 h-3.5" />
                    Blur Mask
                  </button>
                </div>
                {state.annotationRegions.map((ann) => (
                  <div
                    key={ann.id}
                    className="p-2.5 rounded-md bg-slate-50 dark:bg-[#1F2430] border border-slate-200 dark:border-[#2A3244] space-y-2"
                  >
                    <div className="flex items-center justify-between text-xs">
                      <span className="font-medium capitalize">
                        {ann.type} · {ann.id}
                      </span>
                      <button
                        type="button"
                        onClick={() =>
                          onChangeState(
                            {
                              ...state,
                              annotationRegions: state.annotationRegions.filter((a) => a.id !== ann.id),
                            },
                            true,
                          )
                        }
                        className="text-red-500 hover:underline"
                      >
                        Remove
                      </button>
                    </div>
                    {ann.type === 'text' && (
                      <input
                        type="text"
                        value={ann.text}
                        aria-label={`Text for ${ann.id}`}
                        onChange={(e) => {
                          const updated = state.annotationRegions.map((a) =>
                            a.id === ann.id ? {...a, text: e.target.value} : a,
                          );
                          onChangeState({...state, annotationRegions: updated}, false);
                        }}
                        className="w-full px-2 py-1 text-xs rounded bg-white dark:bg-[#161922] border border-slate-200 dark:border-[#2A3244]"
                      />
                    )}
                  </div>
                ))}
              </div>
            )}

            {inspectorTab === 'captions' && (
              <div className="space-y-3">
                <label className="flex items-center justify-between text-xs font-medium text-slate-700 dark:text-slate-200">
                  <span>Show Styled Captions</span>
                  <input
                    type="checkbox"
                    checked={state.captionsEnabled}
                    onChange={(e) => onChangeState({...state, captionsEnabled: e.target.checked}, true)}
                    className="accent-blue-600 w-4 h-4"
                  />
                </label>
                <div className="flex gap-2">
                  <button
                    type="button"
                    onClick={handleExportSrtDownload}
                    className="flex-1 px-2.5 py-1.5 text-xs font-medium rounded-md border border-slate-200 dark:border-[#2A3244] hover:border-blue-500"
                  >
                    Download SRT
                  </button>
                  <button
                    type="button"
                    onClick={handleExportProjectJson}
                    className="flex-1 px-2.5 py-1.5 text-xs font-medium rounded-md border border-slate-200 dark:border-[#2A3244] hover:border-blue-500"
                  >
                    Save .recordly
                  </button>
                </div>
                <div className="space-y-2">
                  {state.autoCaptions.map((cue) => (
                    <div
                      key={cue.id}
                      className="p-2 rounded-md bg-slate-50 dark:bg-[#1F2430] border border-slate-200 dark:border-[#2A3244] space-y-1"
                    >
                      <div className="text-[11px] font-mono text-slate-500">
                        {formatTimecode(cue.startMs)} → {formatTimecode(cue.endMs)}
                      </div>
                      <input
                        type="text"
                        value={cue.text}
                        aria-label={`Caption text for ${cue.id}`}
                        onChange={(e) => {
                          const updated = state.autoCaptions.map((c) =>
                            c.id === cue.id ? {...c, text: e.target.value} : c,
                          );
                          onChangeState({...state, autoCaptions: updated}, false);
                        }}
                        className="w-full px-2 py-1 text-xs rounded bg-white dark:bg-[#161922] border border-slate-200 dark:border-[#2A3244]"
                      />
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        </aside>
      </div>

      {/* Bottom Multi-Track Timeline */}
      <div className="bg-white dark:bg-[#161922] border-t border-slate-200 dark:border-[#242B3A] px-5 py-3">
        <div className="grid grid-cols-[100px_1fr] gap-3 items-center">
          <div className="space-y-2 text-[11px] font-medium text-slate-500 dark:text-slate-400">
            <div className="h-4">Timecode</div>
            <div className="h-7 flex items-center">Video Clips</div>
            <div className="h-6 flex items-center">Zoom</div>
            <div className="h-6 flex items-center">Annotations</div>
            <div className="h-6 flex items-center">Captions</div>
          </div>

          <div
            ref={timelineRef}
            onMouseDown={(e) => {
              isScrubbingRef.current = true;
              scrubTimelineAtClientX(e.clientX);
            }}
            onMouseMove={(e) => {
              if (isScrubbingRef.current) scrubTimelineAtClientX(e.clientX);
            }}
            onMouseUp={() => {
              isScrubbingRef.current = false;
            }}
            onMouseLeave={() => {
              isScrubbingRef.current = false;
            }}
            className="relative select-none cursor-ew-resize space-y-2"
            data-testid="studio-timeline-tracks"
          >
            {/* Ruler */}
            <div className="h-4 flex items-center justify-between text-[10px] font-mono tabular-nums text-slate-400 border-b border-slate-200 dark:border-[#242B3A]">
              {[0, 0.25, 0.5, 0.75, 1].map((frac) => (
                <span key={frac}>{formatTimecode(frac * totalMs)}</span>
              ))}
            </div>

            {/* Video Clips Track */}
            <div className="relative h-7 rounded bg-slate-100 dark:bg-[#0E1015] overflow-hidden flex gap-0.5 p-0.5">
              {state.clipRegions.map((clip) => {
                const dur = Math.max(100, clip.endMs - clip.startMs) / Math.max(0.1, clip.speed);
                const widthPct = (dur / totalMs) * 100;
                return (
                  <div
                    key={clip.id}
                    style={{width: `${widthPct}%`}}
                    className="h-full rounded bg-slate-600 dark:bg-[#334155] px-2 flex items-center justify-between text-[11px] text-white font-medium truncate"
                  >
                    <span className="truncate">{clip.id}</span>
                    <span className="font-mono text-[10px] opacity-80">{clip.speed}x</span>
                  </div>
                );
              })}
            </div>

            {/* Zoom Track */}
            <div className="relative h-6 rounded bg-slate-100 dark:bg-[#0E1015]">
              {state.zoomRegions.map((z) => {
                const left = (z.startMs / totalMs) * 100;
                const width = Math.max(3, ((z.endMs - z.startMs) / totalMs) * 100);
                return (
                  <button
                    key={z.id}
                    type="button"
                    onClick={(ev) => {
                      ev.stopPropagation();
                      setSelectedZoomId(z.id);
                      setInspectorTab('zoom');
                      setPlayheadMs((z.startMs + z.endMs) / 2);
                    }}
                    style={{left: `${left}%`, width: `${width}%`}}
                    className={`absolute top-0.5 bottom-0.5 rounded px-1.5 text-[10px] font-mono text-white truncate transition-colors ${
                      selectedZoomId === z.id ? 'bg-blue-500 ring-1 ring-white' : 'bg-blue-600/85 hover:bg-blue-500'
                    }`}
                  >
                    {ZOOM_DEPTH_SCALES[z.depth]}x
                  </button>
                );
              })}
            </div>

            {/* Annotations Track */}
            <div className="relative h-6 rounded bg-slate-100 dark:bg-[#0E1015]">
              {state.annotationRegions.map((a) => {
                const left = (a.startMs / totalMs) * 100;
                const width = Math.max(3, ((a.endMs - a.startMs) / totalMs) * 100);
                return (
                  <div
                    key={a.id}
                    style={{left: `${left}%`, width: `${width}%`}}
                    className="absolute top-0.5 bottom-0.5 rounded bg-amber-600/85 px-1.5 text-[10px] text-white flex items-center truncate"
                  >
                    {a.text || a.type}
                  </div>
                );
              })}
            </div>

            {/* Captions Track */}
            <div className="relative h-6 rounded bg-slate-100 dark:bg-[#0E1015]">
              {state.autoCaptions.map((c) => {
                const left = (c.startMs / totalMs) * 100;
                const width = Math.max(3, ((c.endMs - c.startMs) / totalMs) * 100);
                return (
                  <div
                    key={c.id}
                    style={{left: `${left}%`, width: `${width}%`}}
                    className="absolute top-0.5 bottom-0.5 rounded bg-indigo-600/80 px-1.5 text-[10px] text-white flex items-center truncate"
                  >
                    {c.text}
                  </div>
                );
              })}
            </div>

            {/* Playhead Line */}
            <div
              style={{left: `${(playheadMs / totalMs) * 100}%`}}
              className="pointer-events-none absolute top-0 bottom-0 w-0.5 bg-blue-500"
            >
              <div className="w-2.5 h-2.5 -ml-[4px] -mt-0.5 rounded-full bg-blue-500" />
            </div>
          </div>
        </div>
      </div>

      {/* Floating Recording HUD Modal */}
      {showRecorderHud && (
        <div
          role="dialog"
          aria-label="Windows 10 Recording HUD"
          className="fixed inset-0 z-50 bg-black/50 flex items-center justify-center p-4"
        >
          <div className="w-full max-w-lg rounded-xl bg-white dark:bg-[#161922] border border-slate-200 dark:border-[#242B3A] p-5 space-y-4 shadow-xl">
            <div className="flex items-center justify-between">
              <div>
                <h2 className="text-base font-semibold text-slate-900 dark:text-white">
                  Windows 10 Recording HUD Preview
                </h2>
                <p className="text-xs text-slate-500 dark:text-slate-400">
                  WGC capture · WASAPI loopback & mic · Media Foundation H.264
                </p>
              </div>
              <button
                type="button"
                aria-label="Close Recording HUD"
                onClick={() => {
                  setIsSimRecording(false);
                  setShowRecorderHud(false);
                }}
                className="p-1.5 rounded-md hover:bg-slate-100 dark:hover:bg-[#1F2430]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="grid grid-cols-3 gap-2">
              {(
                [
                  ['display', 'Display 1 (1080p)', Monitor],
                  ['window', 'Active Window', Film],
                  ['area', 'Custom Area', Square],
                ] as const
              ).map(([id, label, Icon]) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => setRecSource(id)}
                  className={`flex flex-col items-center gap-1.5 p-3 rounded-lg border text-xs font-medium transition-colors ${
                    recSource === id
                      ? 'border-blue-600 bg-blue-50 dark:bg-blue-950/30 text-blue-700 dark:text-blue-300'
                      : 'border-slate-200 dark:border-[#2A3244] text-slate-600 dark:text-slate-300'
                  }`}
                >
                  <Icon className="w-4 h-4" />
                  {label}
                </button>
              ))}
            </div>

            <div className="flex flex-wrap items-center gap-4 text-xs text-slate-700 dark:text-slate-200">
              <label className="inline-flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={recSysAudio}
                  onChange={(e) => setRecSysAudio(e.target.checked)}
                  className="accent-blue-600"
                />
                <Volume2 className="w-3.5 h-3.5" />
                System Audio (WASAPI)
              </label>
              <label className="inline-flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={recMic}
                  onChange={(e) => setRecMic(e.target.checked)}
                  className="accent-blue-600"
                />
                <Mic className="w-3.5 h-3.5" />
                Microphone
              </label>
              <div className="ml-auto flex items-center gap-1">
                {([30, 60, 120] as const).map((f) => (
                  <button
                    key={f}
                    type="button"
                    onClick={() => setRecFps(f)}
                    className={`px-2 py-1 rounded text-xs font-mono border ${
                      recFps === f
                        ? 'bg-blue-600 text-white border-blue-600'
                        : 'border-slate-200 dark:border-[#2A3244]'
                    }`}
                  >
                    {f}fps
                  </button>
                ))}
              </div>
            </div>

            <div className="flex items-center justify-between pt-2 border-t border-slate-200 dark:border-[#242B3A]">
              <span className="text-xs font-mono tabular-nums text-slate-500 dark:text-slate-400">
                {isSimRecording ? `REC ${formatTimecode(simRecMs)}` : 'Capture-excluded HUD ready'}
              </span>
              {!isSimRecording ? (
                <button
                  type="button"
                  onClick={() => {
                    setSimRecMs(0);
                    setIsSimRecording(true);
                  }}
                  className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-semibold rounded-md bg-red-600 hover:bg-red-700 text-white"
                >
                  <Circle className="w-3.5 h-3.5 fill-current" />
                  Start Test Recording
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => {
                    setIsSimRecording(false);
                    setShowRecorderHud(false);
                    showToast(`Captured ${(simRecMs / 1000).toFixed(1)}s simulated take at ${recFps}fps`);
                  }}
                  className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-semibold rounded-md bg-blue-600 hover:bg-blue-700 text-white"
                >
                  <Square className="w-3.5 h-3.5 fill-current" />
                  Stop & Open in Studio
                </button>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Export Media Modal */}
      {showExportModal && (
        <div
          role="dialog"
          aria-label="Export Settings"
          className="fixed inset-0 z-50 bg-black/50 flex items-center justify-center p-4"
        >
          <div className="w-full max-w-md rounded-xl bg-white dark:bg-[#161922] border border-slate-200 dark:border-[#242B3A] p-5 space-y-4 shadow-xl">
            <div className="flex items-center justify-between">
              <h2 className="text-base font-semibold text-slate-900 dark:text-white">
                Export Configuration
              </h2>
              <button
                type="button"
                aria-label="Close Export Settings"
                onClick={() => setShowExportModal(false)}
                className="p-1.5 rounded-md hover:bg-slate-100 dark:hover:bg-[#1F2430]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="grid grid-cols-2 gap-2">
              {(
                [
                  ['mp4', 'MP4 (H.264 / AAC)'],
                  ['gif', 'GIF (2-Pass Palette)'],
                ] as const
              ).map(([fmt, label]) => (
                <button
                  key={fmt}
                  type="button"
                  onClick={() => setExportFormat(fmt)}
                  className={`px-3 py-2 text-xs font-medium rounded-md border ${
                    exportFormat === fmt
                      ? 'bg-blue-600 text-white border-blue-600'
                      : 'border-slate-200 dark:border-[#2A3244] text-slate-700 dark:text-slate-200'
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>

            <div className="grid grid-cols-4 gap-1.5">
              {(['draft', 'standard', 'high', 'studio'] as ExportQuality[]).map((q) => (
                <button
                  key={q}
                  type="button"
                  onClick={() => setExportQuality(q)}
                  className={`py-1.5 text-xs capitalize rounded-md border ${
                    exportQuality === q
                      ? 'bg-blue-600 text-white border-blue-600'
                      : 'border-slate-200 dark:border-[#2A3244]'
                  }`}
                >
                  {q}
                </button>
              ))}
            </div>

            <div className="flex items-center justify-between gap-2 text-xs">
              <div className="flex gap-1">
                {(['720p', '1080p', '1440p', '4K'] as const).map((r) => (
                  <button
                    key={r}
                    type="button"
                    onClick={() => setExportRes(r)}
                    className={`px-2 py-1 font-mono rounded border ${
                      exportRes === r
                        ? 'bg-blue-600 text-white border-blue-600'
                        : 'border-slate-200 dark:border-[#2A3244]'
                    }`}
                  >
                    {r}
                  </button>
                ))}
              </div>
              <div className="flex gap-1">
                {([15, 30, 60] as const).map((f) => (
                  <button
                    key={f}
                    type="button"
                    onClick={() => setExportFps(f)}
                    className={`px-2 py-1 font-mono rounded border ${
                      exportFps === f
                        ? 'bg-blue-600 text-white border-blue-600'
                        : 'border-slate-200 dark:border-[#2A3244]'
                    }`}
                  >
                    {f}
                  </button>
                ))}
              </div>
            </div>

            <label className="flex items-center gap-2 text-xs text-slate-600 dark:text-slate-300">
              <input
                type="checkbox"
                checked={exportSrtSidecar}
                onChange={(e) => setExportSrtSidecar(e.target.checked)}
                className="accent-blue-600"
              />
              Include SRT caption sidecar file
            </label>

            <div className="flex items-center justify-between pt-3 border-t border-slate-200 dark:border-[#242B3A]">
              <span className="text-xs font-mono tabular-nums text-slate-500 dark:text-slate-400">
                Est. size: ~{estimatedMB.toFixed(1)} MB
              </span>
              <div className="flex gap-2">
                {exportSrtSidecar && (
                  <button
                    type="button"
                    onClick={handleExportSrtDownload}
                    className="px-3 py-1.5 text-xs font-medium rounded-md border border-slate-200 dark:border-[#2A3244]"
                  >
                    Save SRT
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => {
                    handleExportProjectJson();
                    setShowExportModal(false);
                  }}
                  className="px-3.5 py-1.5 text-xs font-semibold rounded-md bg-blue-600 hover:bg-blue-700 text-white"
                >
                  Save .recordly Project
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};

interface SliderRowProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  suffix: string;
  onChange: (value: number) => void;
}

const SliderRow: React.FC<SliderRowProps> = ({label, value, min, max, step, suffix, onChange}) => (
  <div className="space-y-1">
    <div className="flex items-center justify-between text-xs">
      <span className="text-slate-600 dark:text-slate-300">{label}</span>
      <span className="font-mono tabular-nums text-slate-500 dark:text-slate-400">
        {value}
        {suffix}
      </span>
    </div>
    <input
      type="range"
      aria-label={label}
      min={min}
      max={max}
      step={step}
      value={value}
      onChange={(e) => onChange(Number(e.target.value))}
      className="w-full accent-blue-600 cursor-pointer"
    />
  </div>
);
