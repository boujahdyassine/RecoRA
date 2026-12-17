import React, {useCallback, useEffect, useMemo, useRef, useState} from 'react';
import {
  Camera,
  Captions,
  Circle,
  Download,
  Film,
  ImagePlus,
  Layers,
  Mic,
  Monitor,
  Moon,
  MousePointer2,
  Pause,
  Play,
  Plus,
  Redo2,
  Scissors,
  Sparkles,
  Square,
  Sun,
  Trash2,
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

interface CustomWallpaperItem {
  id: string;
  name: string;
  dataUrl: string;
}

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
  const [customWallpapers, setCustomWallpapers] = useState<CustomWallpaperItem[]>([]);
  const [loadedWallpaperImg, setLoadedWallpaperImg] = useState<HTMLImageElement | null>(null);

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const timelineRef = useRef<HTMLDivElement | null>(null);
  const wallpaperInputRef = useRef<HTMLInputElement | null>(null);
  const isScrubbingRef = useRef<boolean>(false);

  const totalMs = useMemo(
    () => Math.max(1000, totalOutputDurationMs(state.clipRegions, 16000)),
    [state.clipRegions],
  );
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

  // Load user-uploaded custom wallpaper image into an HTMLImageElement for cover-fit canvas rendering
  useEffect(() => {
    if (!state.wallpaperId.startsWith('data:image/')) {
      setLoadedWallpaperImg(null);
      return;
    }
    let cancelled = false;
    const img = new Image();
    img.onload = () => {
      if (!cancelled) setLoadedWallpaperImg(img);
    };
    img.onerror = () => {
      if (!cancelled) setLoadedWallpaperImg(null);
    };
    img.src = state.wallpaperId;
    return () => {
      cancelled = true;
    };
  }, [state.wallpaperId]);

  const handleUploadWallpaperFile = useCallback(
    (event: React.ChangeEvent<HTMLInputElement>) => {
      const file = event.target.files?.[0];
      event.target.value = '';
      if (!file) return;
      const reader = new FileReader();
      reader.onload = () => {
        const dataUrl = typeof reader.result === 'string' ? reader.result : '';
        if (!dataUrl.startsWith('data:image/')) return;
        const item: CustomWallpaperItem = {
          id: `wp-${Date.now()}`,
          name: file.name,
          dataUrl,
        };
        setCustomWallpapers((prev) => [item, ...prev.filter((w) => w.name !== file.name)].slice(0, 12));
        onChangeState({...state, wallpaperId: dataUrl}, true);
        showToast(`Applied custom wallpaper: ${file.name}`);
      };
      reader.readAsDataURL(file);
    },
    [onChangeState, showToast, state],
  );

  // Render live compositor canvas mirroring RecoRA's native Media Foundation / wgpu compositor
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;
    ctx.clearRect(0, 0, w, h);

    // 1. User custom wallpaper image (cover-fit + optional blur) OR solid background color
    if (loadedWallpaperImg && loadedWallpaperImg.naturalWidth > 0) {
      const sw = loadedWallpaperImg.naturalWidth;
      const sh = loadedWallpaperImg.naturalHeight;
      const srcAspect = sw / sh;
      const dstAspect = w / h;
      let sx = 0;
      let sy = 0;
      let sWidth = sw;
      let sHeight = sh;
      if (srcAspect > dstAspect) {
        sWidth = sh * dstAspect;
        sx = (sw - sWidth) / 2;
      } else {
        sHeight = sw / dstAspect;
        sy = (sh - sHeight) / 2;
      }
      ctx.save();
      if (state.backgroundBlur > 0.01) {
        ctx.filter = `blur(${Math.round(state.backgroundBlur * 16)}px)`;
      }
      ctx.drawImage(loadedWallpaperImg, sx, sy, sWidth, sHeight, 0, 0, w, h);
      ctx.restore();
    } else {
      ctx.fillStyle = state.wallpaperId.startsWith('#') ? state.wallpaperId : '#09090B';
      ctx.fillRect(0, 0, w, h);
    }

    // Architectural subtle grid lines
    ctx.save();
    ctx.strokeStyle = 'rgba(255,255,255,0.05)';
    ctx.lineWidth = 1;
    for (let gx = 48; gx < w; gx += 48) {
      ctx.beginPath();
      ctx.moveTo(gx, 0);
      ctx.lineTo(gx, h);
      ctx.stroke();
    }
    ctx.restore();

    // 2. Padded video frame rect with drop shadow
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
      ctx.shadowColor = `rgba(0,0,0,${(state.shadowIntensity * 0.72).toFixed(2)})`;
      ctx.shadowBlur = 32 * state.shadowIntensity + 8;
      ctx.shadowOffsetY = 14 * state.shadowIntensity;
      roundedPath(fx, fy, fw, fh, rad);
      ctx.fillStyle = '#09090B';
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
    ctx.fillStyle = '#09090B';
    ctx.fillRect(fx, fy, fw, fh);

    // Titlebar
    ctx.fillStyle = '#111113';
    ctx.fillRect(fx, fy, fw, 32);
    ctx.strokeStyle = '#26262C';
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(fx, fy + 32);
    ctx.lineTo(fx + fw, fy + 32);
    ctx.stroke();
    ctx.fillStyle = '#A1A1AA';
    ctx.font = '500 11px "JetBrains Mono", monospace';
    ctx.fillText('WINDOWS 10 CAPTURE  /  crates/recora-capture/src/mf_decoder.rs', fx + 14, fy + 20);

    // Sidebar + code lines inside captured window
    ctx.fillStyle = '#0D0D10';
    ctx.fillRect(fx, fy + 32, fw * 0.22, fh - 32);
    ctx.strokeStyle = '#26262C';
    ctx.beginPath();
    ctx.moveTo(fx + fw * 0.22, fy + 32);
    ctx.lineTo(fx + fw * 0.22, fy + fh);
    ctx.stroke();

    const codeLines = [
      'let reader = MFCreateSourceReaderFromURL(url_hstr, &attrs)?;',
      'out_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;',
      'reader.SetCurrentMediaType(MF_FIRST_VIDEO_STREAM, None, &out_type)?;',
      'let rgba = decoder.decode_rgba_at_ms(source_ms)?;',
      'composite_frame_bgra(rgba, src_w, src_h, out_w, out_h, &mut bgra);',
      'bgra_to_nv12_bt709(&bgra, out_w * 4, out_w, out_h, &mut nv12);',
      'encoder.write_nv12_frame(&nv12, pts_hns)?;',
    ];
    ctx.font = '500 11.5px "JetBrains Mono", monospace';
    codeLines.forEach((line, idx) => {
      const ly = fy + 66 + idx * 24;
      ctx.fillStyle = '#52525B';
      ctx.fillText(String(idx + 1).padStart(2, '0'), fx + fw * 0.25, ly);
      ctx.fillStyle = idx === 3 || idx === 4 ? '#FFFFFF' : '#A1A1AA';
      ctx.fillText(line, fx + fw * 0.295, ly);
    });

    // Architectural boxed callout card inside captured frame
    const cardX = fx + fw * 0.52;
    const cardY = fy + fh * 0.44;
    ctx.fillStyle = '#111113';
    ctx.fillRect(cardX, cardY, fw * 0.38, fh * 0.26);
    ctx.strokeStyle = '#3F3F46';
    ctx.lineWidth = 1;
    ctx.strokeRect(cardX, cardY, fw * 0.38, fh * 0.26);
    ctx.fillStyle = '#EF4444';
    ctx.font = '700 10px "JetBrains Mono", monospace';
    ctx.fillText('01', cardX + 16, cardY + 26);
    ctx.fillStyle = '#FFFFFF';
    ctx.font = '600 13px "DM Sans", sans-serif';
    ctx.fillText('Media Foundation H.264', cardX + 38, cardY + 26);
    ctx.fillStyle = '#8E8E98';
    ctx.font = '400 11px "JetBrains Mono", monospace';
    ctx.fillText('1920x1080  |  60 FPS  |  BT.709 NV12', cardX + 16, cardY + 50);

    // 4. Active Annotations inside video frame
    for (const ann of state.annotationRegions) {
      if (playheadMs < ann.startMs || playheadMs > ann.endMs) continue;
      const ax = fx + (ann.x / 100) * fw;
      const ay = fy + (ann.y / 100) * fh;
      const aw = (ann.width / 100) * fw;
      const ah = (ann.height / 100) * fh;
      if (ann.type === 'blur') {
        ctx.fillStyle = 'rgba(9,9,11,0.92)';
        ctx.fillRect(ax - aw / 2, ay - ah / 2, aw, ah);
        ctx.strokeStyle = '#3F3F46';
        ctx.lineWidth = 1;
        ctx.strokeRect(ax - aw / 2, ay - ah / 2, aw, ah);
      } else {
        ctx.fillStyle = 'rgba(9,9,11,0.94)';
        ctx.fillRect(ax - aw / 2, ay - ah / 2, aw, ah);
        ctx.strokeStyle = '#FFFFFF';
        ctx.lineWidth = 1.5;
        ctx.strokeRect(ax - aw / 2, ay - ah / 2, aw, ah);
        ctx.fillStyle = '#FFFFFF';
        ctx.font = '600 12px "JetBrains Mono", monospace';
        ctx.textAlign = 'center';
        ctx.fillText(ann.text, ax, ay + 4);
        ctx.textAlign = 'left';
      }
    }

    // 5. Crisp 7-point vector arrow cursor + expanding click ripple
    if (state.showCursor) {
      if (cursor.clickProgress !== null && state.cursorClickStyle !== 'none') {
        const r = 10 + cursor.clickProgress * 34;
        const alpha = (1 - cursor.clickProgress) * 0.85;
        ctx.beginPath();
        ctx.arc(fx + cursor.clickX * fw, fy + cursor.clickY * fh, r, 0, Math.PI * 2);
        ctx.strokeStyle = `rgba(96,165,250,${alpha.toFixed(2)})`;
        ctx.lineWidth = 2.5;
        ctx.stroke();
      }
      const cx = fx + cursor.x * fw;
      const cy = fy + cursor.y * fh;
      const s = state.cursorSize * 8.5;
      ctx.save();
      ctx.translate(cx, cy);
      ctx.rotate(state.cursorSway * 0.14);
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.lineTo(0, s * 1.0);
      ctx.lineTo(s * 0.28, s * 0.74);
      ctx.lineTo(s * 0.45, s * 1.06);
      ctx.lineTo(s * 0.58, s * 0.99);
      ctx.lineTo(s * 0.42, s * 0.68);
      ctx.lineTo(s * 0.74, s * 0.68);
      ctx.closePath();
      ctx.fillStyle = '#FFFFFF';
      ctx.fill();
      ctx.strokeStyle = '#09090B';
      ctx.lineWidth = 1.6;
      ctx.stroke();
      ctx.restore();
    }

    ctx.restore(); // end video clip

    // Crisp hairline border on video frame
    roundedPath(fx, fy, fw, fh, rad);
    ctx.strokeStyle = 'rgba(255,255,255,0.18)';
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
            : 0;

      ctx.save();
      roundedPath(px, py, pipSize, pipSize, pipRad);
      ctx.clip();
      ctx.fillStyle = '#18181B';
      ctx.fillRect(px, py, pipSize, pipSize);
      ctx.fillStyle = '#71717A';
      ctx.beginPath();
      ctx.arc(px + pipSize / 2, py + pipSize * 0.38, pipSize * 0.19, 0, Math.PI * 2);
      ctx.fill();
      ctx.beginPath();
      ctx.arc(px + pipSize / 2, py + pipSize * 0.96, pipSize * 0.36, Math.PI, 0);
      ctx.fill();
      ctx.restore();

      roundedPath(px, py, pipSize, pipSize, pipRad);
      ctx.strokeStyle = 'rgba(255,255,255,0.55)';
      ctx.lineWidth = 1.5;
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
        ctx.fillStyle = 'rgba(9,9,11,0.9)';
        ctx.fillRect(bx, by, boxW, boxH);
        ctx.strokeStyle = 'rgba(255,255,255,0.22)';
        ctx.lineWidth = 1;
        ctx.strokeRect(bx, by, boxW, boxH);
        ctx.fillStyle = '#FFFFFF';
        ctx.textAlign = 'center';
        ctx.fillText(cue.text, w / 2, by + boxH - 11);
        ctx.textAlign = 'left';
      }
    }
  }, [state, playheadMs, camera, cursor, loadedWallpaperImg]);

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

  const handleDeleteSelectedZoom = () => {
    if (!selectedZoom) return;
    const remaining = state.zoomRegions.filter((z) => z.id !== selectedZoom.id);
    onChangeState({...state, zoomRegions: remaining}, true);
    setSelectedZoomId(remaining[0]?.id ?? '');
    showToast(`Removed ${selectedZoom.id}`);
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

  const selectedZoom =
    state.zoomRegions.find((z) => z.id === selectedZoomId) ?? state.zoomRegions[0];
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

  const tabBoxClass = (active: boolean) =>
    active
      ? 'bg-zinc-950 text-white border-zinc-950 dark:bg-white dark:text-zinc-950 dark:border-white font-semibold'
      : 'bg-white dark:bg-[#111113] border-zinc-300 dark:border-[#26262C] text-zinc-700 dark:text-zinc-300 hover:border-zinc-950 dark:hover:border-zinc-500';

  return (
    <div className="flex flex-col flex-1 min-h-0">
      {/* Sharp Boxed Studio Sub-Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-3 px-5 py-2 bg-white dark:bg-[#111113] border-b border-zinc-300 dark:border-[#26262C]">
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => setShowRecorderHud(true)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-mono font-semibold bg-red-600 hover:bg-red-700 text-white transition-colors whitespace-nowrap shrink-0"
          >
            <Circle className="w-3 h-3 fill-current" />
            Record HUD
          </button>
          <div className="h-4 w-px bg-zinc-300 dark:bg-[#26262C] mx-1" />
          <button
            type="button"
            onClick={onUndo}
            disabled={!canUndo}
            aria-label="Undo"
            className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-mono border border-zinc-300 dark:border-[#26262C] bg-white dark:bg-[#111113] text-zinc-800 dark:text-zinc-200 hover:border-zinc-950 dark:hover:border-white disabled:opacity-40 transition-colors whitespace-nowrap shrink-0"
          >
            <Undo2 className="w-3.5 h-3.5" />
            Undo
          </button>
          <button
            type="button"
            onClick={onRedo}
            disabled={!canRedo}
            aria-label="Redo"
            className="inline-flex items-center gap-1 px-2.5 py-1.5 text-xs font-mono border border-zinc-300 dark:border-[#26262C] bg-white dark:bg-[#111113] text-zinc-800 dark:text-zinc-200 hover:border-zinc-950 dark:hover:border-white disabled:opacity-40 transition-colors whitespace-nowrap shrink-0"
          >
            <Redo2 className="w-3.5 h-3.5" />
            Redo
          </button>
          {statusNotice && (
            <span className="ml-2 text-xs font-mono text-zinc-700 dark:text-zinc-300">
              {statusNotice}
            </span>
          )}
        </div>

        <div className="flex items-center gap-2">
          <span className="text-xs font-mono tabular-nums text-zinc-600 dark:text-zinc-400 mr-1">
            {formatTimecode(playheadMs)} / {formatTimecode(totalMs)} · Zoom {camera.scale.toFixed(2)}x
          </span>
          <button
            type="button"
            onClick={onToggleTheme}
            aria-label={isDark ? 'Switch to light theme' : 'Switch to dark theme'}
            className="inline-flex items-center gap-1.5 px-2.5 py-1.5 text-xs font-mono border border-zinc-300 dark:border-[#26262C] bg-white dark:bg-[#111113] text-zinc-800 dark:text-zinc-200 hover:border-zinc-950 dark:hover:border-white transition-colors whitespace-nowrap shrink-0"
          >
            {isDark ? <Sun className="w-3.5 h-3.5" /> : <Moon className="w-3.5 h-3.5" />}
            {isDark ? 'Light' : 'Dark'}
          </button>
          <button
            type="button"
            onClick={() => setShowExportModal(true)}
            className="inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-mono font-semibold bg-zinc-950 hover:bg-zinc-800 text-white dark:bg-white dark:hover:bg-zinc-200 dark:text-zinc-950 transition-colors whitespace-nowrap shrink-0"
          >
            <Download className="w-3.5 h-3.5" />
            Export Media
          </button>
        </div>
      </div>

      {/* Main Split: Live Compositor Stage + Right Boxed Inspector */}
      <div className="flex-1 grid grid-cols-1 lg:grid-cols-[1fr_350px] min-h-0">
        {/* Left: Live Compositor Preview Stage */}
        <div className="flex flex-col items-center justify-center p-5 bg-[#F4F4F5] dark:bg-[#09090B] min-h-[340px]">
          <div className="w-full max-w-[840px]">
            <canvas
              ref={canvasRef}
              width={960}
              height={540}
              data-testid="studio-preview-canvas"
              className="w-full aspect-video border border-zinc-300 dark:border-[#26262C] block"
            />
            <div className="mt-3 flex flex-wrap items-center justify-between gap-2 p-2.5 bg-white dark:bg-[#111113] border border-zinc-300 dark:border-[#26262C] text-xs">
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => setIsPlaying((p) => !p)}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 font-mono font-semibold bg-zinc-950 hover:bg-zinc-800 text-white dark:bg-white dark:hover:bg-zinc-200 dark:text-zinc-950 transition-colors"
                >
                  {isPlaying ? <Pause className="w-3.5 h-3.5" /> : <Play className="w-3.5 h-3.5" />}
                  {isPlaying ? 'Pause' : 'Play'}
                </button>
                <button
                  type="button"
                  onClick={handleSplitClip}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1.5 font-mono border border-zinc-300 dark:border-[#26262C] bg-white dark:bg-[#111113] text-zinc-800 dark:text-zinc-200 hover:border-zinc-950 dark:hover:border-white transition-colors"
                >
                  <Scissors className="w-3.5 h-3.5" />
                  Split Clip
                </button>
                <button
                  type="button"
                  onClick={handleAddZoom}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1.5 font-mono border border-zinc-300 dark:border-[#26262C] bg-white dark:bg-[#111113] text-zinc-800 dark:text-zinc-200 hover:border-zinc-950 dark:hover:border-white transition-colors"
                >
                  <ZoomIn className="w-3.5 h-3.5" />
                  Add Zoom
                </button>
              </div>
              <span className="font-mono tabular-nums text-[11px] text-zinc-500 dark:text-zinc-400">
                {state.aspectRatio} · Media Foundation + wgpu parity
              </span>
            </div>
          </div>
        </div>

        {/* Right: Boxed Studio Inspector */}
        <aside className="flex flex-col bg-white dark:bg-[#09090B] border-t lg:border-t-0 lg:border-l border-zinc-300 dark:border-[#26262C] min-h-0">
          <div
            className="grid grid-cols-3 gap-1 p-2.5 border-b border-zinc-300 dark:border-[#26262C] bg-zinc-50 dark:bg-[#111113]"
            role="tablist"
          >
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
                  className={`inline-flex items-center justify-center gap-1.5 px-2 py-1.5 text-xs font-mono border transition-colors whitespace-nowrap ${tabBoxClass(active)}`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  {label}
                </button>
              );
            })}
          </div>

          <div className="flex-1 overflow-y-auto p-3.5 space-y-3.5 text-sm">
            {inspectorTab === 'scene' && (
              <>
                <InspectorBox index="01" title="Aspect Ratio">
                  <div className="grid grid-cols-3 gap-1.5">
                    {(['16:9', '9:16', '1:1', '4:3', '4:5', 'auto'] as AspectRatio[]).map((ratio) => (
                      <button
                        key={ratio}
                        type="button"
                        onClick={() => onChangeState({...state, aspectRatio: ratio}, true)}
                        className={`px-2 py-1.5 text-xs font-mono border transition-colors ${tabBoxClass(state.aspectRatio === ratio)}`}
                      >
                        {ratio}
                      </button>
                    ))}
                  </div>
                </InspectorBox>

                <InspectorBox index="02" title="Custom Background">
                  <div className="space-y-2.5">
                    <input
                      ref={wallpaperInputRef}
                      type="file"
                      accept="image/png,image/jpeg,image/webp,image/bmp"
                      onChange={handleUploadWallpaperFile}
                      className="hidden"
                    />
                    <button
                      type="button"
                      onClick={() => wallpaperInputRef.current?.click()}
                      className="w-full inline-flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-mono font-semibold bg-zinc-950 text-white dark:bg-white dark:text-zinc-950 hover:opacity-90 transition-opacity"
                    >
                      <ImagePlus className="w-3.5 h-3.5" />
                      Add Wallpaper Image...
                    </button>

                    <div className="flex items-center justify-between gap-2 pt-0.5">
                      <label className="inline-flex items-center gap-2 text-xs font-mono text-zinc-600 dark:text-zinc-300 cursor-pointer">
                        <input
                          type="color"
                          aria-label="Solid Background Color"
                          value={state.wallpaperId.startsWith('#') ? state.wallpaperId : '#09090b'}
                          onChange={(e) => onChangeState({...state, wallpaperId: e.target.value}, true)}
                          className="w-6 h-6 p-0 border border-zinc-300 dark:border-[#3F3F48] bg-transparent cursor-pointer"
                        />
                        <span>Solid Color</span>
                      </label>
                      <button
                        type="button"
                        onClick={() => onChangeState({...state, wallpaperId: '#09090b'}, true)}
                        className="px-2.5 py-1 text-[11px] font-mono border border-zinc-300 dark:border-[#26262C] text-zinc-700 dark:text-zinc-300 hover:border-zinc-950 dark:hover:border-white"
                      >
                        Reset Dark
                      </button>
                    </div>

                    {customWallpapers.length > 0 && (
                      <div className="space-y-1.5 pt-1 border-t border-zinc-200 dark:border-[#26262C]">
                        <div className="text-[10px] font-mono uppercase tracking-wider text-zinc-500">
                          Your Wallpapers
                        </div>
                        {customWallpapers.map((wp) => {
                          const active = state.wallpaperId === wp.dataUrl;
                          return (
                            <div key={wp.id} className="flex items-center gap-1">
                              <button
                                type="button"
                                onClick={() => onChangeState({...state, wallpaperId: wp.dataUrl}, true)}
                                className={`flex-1 min-w-0 flex items-center gap-2 px-2 py-1.5 border text-left text-xs transition-colors ${tabBoxClass(active)}`}
                              >
                                <img
                                  src={wp.dataUrl}
                                  alt={wp.name}
                                  className="w-5 h-5 object-cover shrink-0 border border-white/20"
                                />
                                <span className="truncate font-mono text-[11px]">{wp.name}</span>
                              </button>
                              <button
                                type="button"
                                aria-label={`Remove ${wp.name}`}
                                onClick={() => {
                                  setCustomWallpapers((prev) => prev.filter((item) => item.id !== wp.id));
                                  if (state.wallpaperId === wp.dataUrl) {
                                    onChangeState({...state, wallpaperId: '#09090b'}, true);
                                  }
                                }}
                                className="p-1.5 border border-zinc-300 dark:border-[#26262C] text-zinc-500 hover:text-red-500 hover:border-red-500"
                              >
                                <X className="w-3.5 h-3.5" />
                              </button>
                            </div>
                          );
                        })}
                      </div>
                    )}
                  </div>
                </InspectorBox>

                <InspectorBox index="03" title="Frame Geometry">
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
                      label="Corner Radius"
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
                    <SliderRow
                      label="Backdrop Blur"
                      value={Math.round(state.backgroundBlur * 100)}
                      min={0}
                      max={100}
                      step={5}
                      suffix="%"
                      onChange={(v) => onChangeState({...state, backgroundBlur: v / 100}, false)}
                    />
                  </div>
                </InspectorBox>
              </>
            )}

            {inspectorTab === 'cursor' && (
              <>
                <InspectorBox index="01" title="Smoothed Vector Pointer">
                  <div className="space-y-3">
                    <label className="flex items-center justify-between text-xs text-zinc-800 dark:text-zinc-200">
                      <span>Show Smoothed Vector Cursor</span>
                      <input
                        type="checkbox"
                        checked={state.showCursor}
                        onChange={(e) => onChangeState({...state, showCursor: e.target.checked}, true)}
                        className="accent-zinc-950 dark:accent-white w-4 h-4"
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
                  </div>
                </InspectorBox>

                <InspectorBox index="02" title="Click Ripple Style">
                  <div className="grid grid-cols-3 gap-1.5">
                    {(['none', 'ring', 'pulse', 'ripple', 'spotlight'] as CursorClickStyle[]).map((style) => (
                      <button
                        key={style}
                        type="button"
                        onClick={() => onChangeState({...state, cursorClickStyle: style}, true)}
                        className={`px-2 py-1.5 text-xs font-mono capitalize border ${tabBoxClass(state.cursorClickStyle === style)}`}
                      >
                        {style}
                      </button>
                    ))}
                  </div>
                </InspectorBox>
              </>
            )}

            {inspectorTab === 'zoom' && (
              <>
                <InspectorBox index="01" title="Transition Easing Curve">
                  <div className="grid grid-cols-3 gap-1.5">
                    {(['recordly', 'glide', 'smooth', 'snappy', 'linear'] as ZoomTransitionEasing[]).map((e) => (
                      <button
                        key={e}
                        type="button"
                        onClick={() => onChangeState({...state, zoomEasing: e}, true)}
                        className={`px-2 py-1.5 text-xs font-mono capitalize border ${tabBoxClass(state.zoomEasing === e)}`}
                      >
                        {e}
                      </button>
                    ))}
                  </div>
                </InspectorBox>

                {selectedZoom && (
                  <InspectorBox index="02" title={`Active Region: ${selectedZoom.id}`}>
                    <div className="space-y-3">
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
                            className={`py-1.5 text-xs font-mono border ${tabBoxClass(selectedZoom.depth === depth)}`}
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
                      <button
                        type="button"
                        onClick={handleDeleteSelectedZoom}
                        className="w-full inline-flex items-center justify-center gap-1.5 px-3 py-1.5 text-xs font-mono border border-red-500/40 text-red-600 dark:text-red-400 hover:bg-red-500/10 transition-colors"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                        Delete {selectedZoom.id}
                      </button>
                    </div>
                  </InspectorBox>
                )}
              </>
            )}

            {inspectorTab === 'webcam' && (
              <InspectorBox index="01" title="Webcam PiP Overlay">
                <div className="space-y-3.5">
                  <label className="flex items-center justify-between text-xs text-zinc-800 dark:text-zinc-200">
                    <span>Enable Webcam PiP Overlay</span>
                    <input
                      type="checkbox"
                      checked={state.webcamEnabled}
                      onChange={(e) => onChangeState({...state, webcamEnabled: e.target.checked}, true)}
                      className="accent-zinc-950 dark:accent-white w-4 h-4"
                    />
                  </label>
                  <div className="grid grid-cols-3 gap-1.5">
                    {(['circle', 'squircle', 'rectangle'] as WebcamShape[]).map((shape) => (
                      <button
                        key={shape}
                        type="button"
                        onClick={() => onChangeState({...state, webcamShape: shape}, true)}
                        className={`px-2 py-1.5 text-xs font-mono capitalize border ${tabBoxClass(state.webcamShape === shape)}`}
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
              </InspectorBox>
            )}

            {inspectorTab === 'annotate' && (
              <>
                <InspectorBox index="01" title="Insert Overlay">
                  <div className="grid grid-cols-2 gap-1.5">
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
                      className="inline-flex items-center justify-center gap-1 px-2.5 py-1.5 text-xs font-mono font-semibold bg-zinc-950 text-white dark:bg-white dark:text-zinc-950"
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
                      className="inline-flex items-center justify-center gap-1 px-2.5 py-1.5 text-xs font-mono border border-zinc-300 dark:border-[#26262C] bg-white dark:bg-[#111113] hover:border-zinc-950 dark:hover:border-white"
                    >
                      <Plus className="w-3.5 h-3.5" />
                      Blur Mask
                    </button>
                  </div>
                </InspectorBox>

                {state.annotationRegions.map((ann) => (
                  <div
                    key={ann.id}
                    className="p-3 bg-white dark:bg-[#111113] border border-zinc-300 dark:border-[#26262C] space-y-2"
                  >
                    <div className="flex items-center justify-between text-xs font-mono">
                      <span className="capitalize">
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
                        className="w-full px-2 py-1.5 text-xs font-mono bg-zinc-50 dark:bg-[#09090B] border border-zinc-300 dark:border-[#26262C]"
                      />
                    )}
                  </div>
                ))}
              </>
            )}

            {inspectorTab === 'captions' && (
              <>
                <InspectorBox index="01" title="Subtitle Overlay & Export">
                  <div className="space-y-3">
                    <label className="flex items-center justify-between text-xs text-zinc-800 dark:text-zinc-200">
                      <span>Show Styled Captions</span>
                      <input
                        type="checkbox"
                        checked={state.captionsEnabled}
                        onChange={(e) => onChangeState({...state, captionsEnabled: e.target.checked}, true)}
                        className="accent-zinc-950 dark:accent-white w-4 h-4"
                      />
                    </label>
                    <div className="grid grid-cols-2 gap-1.5">
                      <button
                        type="button"
                        onClick={handleExportSrtDownload}
                        className="px-2.5 py-1.5 text-xs font-mono border border-zinc-300 dark:border-[#26262C] hover:border-zinc-950 dark:hover:border-white"
                      >
                        Download SRT
                      </button>
                      <button
                        type="button"
                        onClick={handleExportProjectJson}
                        className="px-2.5 py-1.5 text-xs font-mono font-semibold bg-zinc-950 text-white dark:bg-white dark:text-zinc-950"
                      >
                        Save .recordly
                      </button>
                    </div>
                  </div>
                </InspectorBox>

                <div className="space-y-2">
                  {state.autoCaptions.map((cue) => (
                    <div
                      key={cue.id}
                      className="p-2.5 bg-white dark:bg-[#111113] border border-zinc-300 dark:border-[#26262C] space-y-1.5"
                    >
                      <div className="text-[11px] font-mono text-zinc-500">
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
                        className="w-full px-2 py-1.5 text-xs font-mono bg-zinc-50 dark:bg-[#09090B] border border-zinc-300 dark:border-[#26262C]"
                      />
                    </div>
                  ))}
                </div>
              </>
            )}
          </div>
        </aside>
      </div>

      {/* Bottom Boxed Multi-Track Timeline */}
      <div className="bg-white dark:bg-[#111113] border-t border-zinc-300 dark:border-[#26262C] px-5 py-3">
        <div className="grid grid-cols-[106px_1fr] gap-3 items-center">
          <div className="space-y-1.5 text-[10px] font-mono text-zinc-500 dark:text-zinc-400">
            <div className="h-4">TIMECODE</div>
            <div className="h-7 flex items-center">01 CLIPS</div>
            <div className="h-6 flex items-center">02 ZOOM</div>
            <div className="h-6 flex items-center">03 ANNOTATE</div>
            <div className="h-6 flex items-center">04 CAPTIONS</div>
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
            className="relative select-none cursor-ew-resize space-y-1.5"
            data-testid="studio-timeline-tracks"
          >
            {/* Ruler */}
            <div className="h-4 flex items-center justify-between text-[10px] font-mono tabular-nums text-zinc-500 border-b border-zinc-300 dark:border-[#26262C]">
              {[0, 0.25, 0.5, 0.75, 1].map((frac) => (
                <span key={frac}>{formatTimecode(frac * totalMs)}</span>
              ))}
            </div>

            {/* Video Clips Track */}
            <div className="relative h-7 bg-zinc-100 dark:bg-[#09090B] border border-zinc-300 dark:border-[#26262C] overflow-hidden flex gap-0.5 p-0.5">
              {state.clipRegions.map((clip) => {
                const dur = Math.max(100, clip.endMs - clip.startMs) / Math.max(0.1, clip.speed);
                const widthPct = (dur / totalMs) * 100;
                return (
                  <div
                    key={clip.id}
                    style={{width: `${widthPct}%`}}
                    className="h-full bg-zinc-700 dark:bg-[#27272E] border border-zinc-500/50 dark:border-[#3F3F48] px-2 flex items-center justify-between text-[11px] font-mono text-white truncate"
                  >
                    <span className="truncate">{clip.id}</span>
                    <span className="text-[10px] opacity-80">{clip.speed}x</span>
                  </div>
                );
              })}
            </div>

            {/* Zoom Track */}
            <div className="relative h-6 bg-zinc-100 dark:bg-[#09090B] border border-zinc-300 dark:border-[#26262C]">
              {state.zoomRegions.map((z) => {
                const left = (z.startMs / totalMs) * 100;
                const width = Math.max(3, ((z.endMs - z.startMs) / totalMs) * 100);
                const active = selectedZoomId === z.id;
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
                    className={`absolute top-0.5 bottom-0.5 px-1.5 text-[10px] font-mono truncate border transition-colors ${
                      active
                        ? 'bg-zinc-950 text-white border-zinc-950 dark:bg-white dark:text-zinc-950 dark:border-white font-semibold'
                        : 'bg-[#0F1D32] text-[#60A5FA] border-[#60A5FA]/50 hover:border-[#60A5FA]'
                    }`}
                  >
                    {ZOOM_DEPTH_SCALES[z.depth]}x
                  </button>
                );
              })}
            </div>

            {/* Annotations Track */}
            <div className="relative h-6 bg-zinc-100 dark:bg-[#09090B] border border-zinc-300 dark:border-[#26262C]">
              {state.annotationRegions.map((a) => {
                const left = (a.startMs / totalMs) * 100;
                const width = Math.max(3, ((a.endMs - a.startMs) / totalMs) * 100);
                return (
                  <div
                    key={a.id}
                    style={{left: `${left}%`, width: `${width}%`}}
                    className="absolute top-0.5 bottom-0.5 bg-[#261D0B] border border-amber-500/60 text-amber-400 px-1.5 text-[10px] font-mono flex items-center truncate"
                  >
                    {a.text || a.type}
                  </div>
                );
              })}
            </div>

            {/* Captions Track */}
            <div className="relative h-6 bg-zinc-100 dark:bg-[#09090B] border border-zinc-300 dark:border-[#26262C]">
              {state.autoCaptions.map((c) => {
                const left = (c.startMs / totalMs) * 100;
                const width = Math.max(3, ((c.endMs - c.startMs) / totalMs) * 100);
                return (
                  <div
                    key={c.id}
                    style={{left: `${left}%`, width: `${width}%`}}
                    className="absolute top-0.5 bottom-0.5 bg-zinc-800 dark:bg-[#231B38] border border-zinc-500 dark:border-violet-400/50 text-zinc-100 px-1.5 text-[10px] font-mono flex items-center truncate"
                  >
                    {c.text}
                  </div>
                );
              })}
            </div>

            {/* Crimson Vertical Playhead with Square Cap */}
            <div
              style={{left: `${(playheadMs / totalMs) * 100}%`}}
              className="pointer-events-none absolute top-0 bottom-0 w-0.5 bg-red-500"
            >
              <div className="w-2.5 h-2.5 -ml-[4px] -mt-0.5 bg-red-500" />
            </div>
          </div>
        </div>
      </div>

      {/* Boxed Recording HUD Modal */}
      {showRecorderHud && (
        <div
          role="dialog"
          aria-label="Windows 10 Recording HUD"
          className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4"
        >
          <div className="w-full max-w-lg bg-white dark:bg-[#111113] border border-zinc-300 dark:border-[#3F3F48] p-5 space-y-4">
            <div className="flex items-center justify-between pb-3 border-b border-zinc-300 dark:border-[#26262C]">
              <div>
                <h2 className="text-sm font-mono font-semibold text-zinc-950 dark:text-white">
                  <span className="text-red-500 mr-2">01</span>
                  Windows 10 Recording HUD
                </h2>
                <p className="text-xs text-zinc-500 dark:text-zinc-400 mt-0.5">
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
                className="p-1.5 border border-zinc-300 dark:border-[#26262C] hover:border-zinc-950 dark:hover:border-white"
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
                  className={`flex flex-col items-center gap-1.5 p-3 border text-xs font-mono transition-colors ${tabBoxClass(recSource === id)}`}
                >
                  <Icon className="w-4 h-4" />
                  {label}
                </button>
              ))}
            </div>

            <div className="flex flex-wrap items-center gap-4 text-xs text-zinc-800 dark:text-zinc-200">
              <label className="inline-flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={recSysAudio}
                  onChange={(e) => setRecSysAudio(e.target.checked)}
                  className="accent-zinc-950 dark:accent-white"
                />
                <Volume2 className="w-3.5 h-3.5" />
                System Audio (WASAPI)
              </label>
              <label className="inline-flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={recMic}
                  onChange={(e) => setRecMic(e.target.checked)}
                  className="accent-zinc-950 dark:accent-white"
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
                    className={`px-2 py-1 text-xs font-mono border ${tabBoxClass(recFps === f)}`}
                  >
                    {f}fps
                  </button>
                ))}
              </div>
            </div>

            <div className="flex items-center justify-between pt-3 border-t border-zinc-300 dark:border-[#26262C]">
              <span className="text-xs font-mono tabular-nums text-zinc-500 dark:text-zinc-400">
                {isSimRecording ? `REC ${formatTimecode(simRecMs)}` : 'Capture-excluded HUD ready'}
              </span>
              {!isSimRecording ? (
                <button
                  type="button"
                  onClick={() => {
                    setSimRecMs(0);
                    setIsSimRecording(true);
                  }}
                  className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-mono font-semibold bg-zinc-950 text-white dark:bg-white dark:text-zinc-950"
                >
                  <Circle className="w-3 h-3 fill-current text-red-500" />
                  Start Test Recording
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => {
                    setIsSimRecording(false);
                    setShowRecorderHud(false);
                    showToast(`Captured ${(simRecMs / 1000).toFixed(1)}s take at ${recFps}fps`);
                  }}
                  className="inline-flex items-center gap-1.5 px-4 py-2 text-xs font-mono font-semibold bg-red-600 hover:bg-red-700 text-white"
                >
                  <Square className="w-3 h-3 fill-current" />
                  Stop & Open in Studio
                </button>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Boxed Export Configuration Modal */}
      {showExportModal && (
        <div
          role="dialog"
          aria-label="Export Settings"
          className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4"
        >
          <div className="w-full max-w-lg bg-white dark:bg-[#111113] border border-zinc-300 dark:border-[#3F3F48] p-5 space-y-4">
            <div className="flex items-center justify-between pb-3 border-b border-zinc-300 dark:border-[#26262C]">
              <h2 className="text-sm font-mono font-semibold text-zinc-950 dark:text-white">
                <span className="text-red-500 mr-2">01</span>
                Export Configuration
              </h2>
              <button
                type="button"
                aria-label="Close Export Settings"
                onClick={() => setShowExportModal(false)}
                className="p-1.5 border border-zinc-300 dark:border-[#26262C] hover:border-zinc-950 dark:hover:border-white"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="grid grid-cols-2 gap-1.5">
              {(
                [
                  ['mp4', 'MP4 (Native H.264)'],
                  ['gif', 'GIF (Standalone)'],
                ] as const
              ).map(([fmt, label]) => (
                <button
                  key={fmt}
                  type="button"
                  onClick={() => setExportFormat(fmt)}
                  className={`px-3 py-2 text-xs font-mono border ${tabBoxClass(exportFormat === fmt)}`}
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
                  className={`py-1.5 text-xs font-mono capitalize border ${tabBoxClass(exportQuality === q)}`}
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
                    className={`px-2 py-1 font-mono border ${tabBoxClass(exportRes === r)}`}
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
                    className={`px-2 py-1 font-mono border ${tabBoxClass(exportFps === f)}`}
                  >
                    {f}
                  </button>
                ))}
              </div>
            </div>

            <label className="flex items-center gap-2 text-xs text-zinc-700 dark:text-zinc-300">
              <input
                type="checkbox"
                checked={exportSrtSidecar}
                onChange={(e) => setExportSrtSidecar(e.target.checked)}
                className="accent-zinc-950 dark:accent-white"
              />
              Include SRT caption sidecar file
            </label>

            <div className="flex items-center justify-between gap-3 pt-3 border-t border-zinc-300 dark:border-[#26262C]">
              <span className="text-xs font-mono tabular-nums whitespace-nowrap shrink-0 text-zinc-500 dark:text-zinc-400">
                Est. size: ~{estimatedMB.toFixed(1)} MB
              </span>
              <div className="flex items-center gap-2 shrink-0">
                {exportSrtSidecar && (
                  <button
                    type="button"
                    onClick={handleExportSrtDownload}
                    className="px-3 py-1.5 text-xs font-mono whitespace-nowrap shrink-0 border border-zinc-300 dark:border-[#26262C] hover:border-zinc-950 dark:hover:border-white"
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
                  className="px-3.5 py-1.5 text-xs font-mono font-semibold whitespace-nowrap shrink-0 bg-zinc-950 text-white dark:bg-white dark:text-zinc-950"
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

interface InspectorBoxProps {
  index: string;
  title: string;
  children: React.ReactNode;
}

const InspectorBox: React.FC<InspectorBoxProps> = ({index, title, children}) => (
  <div className="p-3 bg-white dark:bg-[#111113] border border-zinc-300 dark:border-[#26262C] space-y-2.5">
    <div className="flex items-center gap-2 text-xs font-mono">
      <span className="text-red-500 font-bold">{index}</span>
      <span className="font-semibold text-zinc-950 dark:text-white">{title}</span>
    </div>
    {children}
  </div>
);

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
      <span className="text-zinc-600 dark:text-zinc-300">{label}</span>
      <span className="font-mono tabular-nums text-zinc-500 dark:text-zinc-400">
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
      className="w-full accent-zinc-950 dark:accent-white cursor-pointer"
    />
  </div>
);
