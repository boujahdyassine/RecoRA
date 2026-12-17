/**
 * Pure TypeScript mirror of RecoRA's Rust core (`recora-core`, `recora-timeline`, `recora-export`)
 * powering the live Studio Simulator and `.recordly` Migrator with 1:1 math parity.
 */

export type AspectRatio = '16:9' | '9:16' | '1:1' | '4:3' | '4:5' | 'auto';
export type ZoomTransitionEasing = 'recordly' | 'glide' | 'smooth' | 'snappy' | 'linear';
export type WebcamShape = 'circle' | 'squircle' | 'rectangle';
export type CursorClickStyle = 'none' | 'ring' | 'pulse' | 'ripple' | 'spotlight';
export type ExportFormat = 'mp4' | 'gif';
export type ExportQuality = 'draft' | 'standard' | 'high' | 'studio';

export interface TrimRegion {
  id: string;
  startMs: number;
  endMs: number;
}

export interface ClipRegion {
  id: string;
  startMs: number;
  endMs: number;
  sourceStartMs?: number;
  speed: number;
}

export interface ZoomRegion {
  id: string;
  startMs: number;
  endMs: number;
  depth: 1 | 2 | 3 | 4 | 5 | 6;
  focus: {cx: number; cy: number};
  followCursor?: boolean;
}

export interface AnnotationRegion {
  id: string;
  startMs: number;
  endMs: number;
  type: 'text' | 'blur' | 'figure';
  text: string;
  x: number; // 0..100%
  y: number; // 0..100%
  width: number;
  height: number;
}

export interface CaptionCue {
  id: string;
  startMs: number;
  endMs: number;
  text: string;
}

export interface StudioState {
  wallpaperId: string;
  aspectRatio: AspectRatio;
  padding: number;
  borderRadius: number;
  shadowIntensity: number;
  backgroundBlur: number;
  showCursor: boolean;
  cursorSize: number;
  cursorSmoothing: number;
  cursorSway: number;
  cursorClickStyle: CursorClickStyle;
  cursorClickBounce: number;
  zoomEasing: ZoomTransitionEasing;
  zoomMotionBlur: number;
  connectZooms: boolean;
  webcamEnabled: boolean;
  webcamShape: WebcamShape;
  webcamSize: number;
  webcamRoundness: number;
  captionsEnabled: boolean;
  captionFontSize: number;
  clipRegions: ClipRegion[];
  zoomRegions: ZoomRegion[];
  annotationRegions: AnnotationRegion[];
  autoCaptions: CaptionCue[];
}

export interface WallpaperPreset {
  id: string;
  label: string;
  colorA: string;
  colorB: string;
}

export const WALLPAPER_PRESETS: WallpaperPreset[] = [
  {id: 'gradient:tahoe-dark', label: 'Tahoe Dark', colorA: '#0F172A', colorB: '#1E3A8A'},
  {id: 'gradient:windows-bloom', label: 'Windows Bloom', colorA: '#1D4ED8', colorB: '#0EA5E9'},
  {id: 'gradient:tahoe-light', label: 'Tahoe Light', colorA: '#DBEAFE', colorB: '#93C5FD'},
  {id: 'gradient:sequoia-dusk', label: 'Sequoia Dusk', colorA: '#1E293B', colorB: '#C2410C'},
  {id: 'gradient:slate-studio', label: 'Slate Studio', colorA: '#111827', colorB: '#334155'},
  {id: 'gradient:sonoma-horizon', label: 'Sonoma Horizon', colorA: '#0F766E', colorB: '#1E40AF'},
];

export const ZOOM_DEPTH_SCALES: Record<ZoomRegion['depth'], number> = {
  1: 1.25,
  2: 1.5,
  3: 1.8,
  4: 2.2,
  5: 3.5,
  6: 5.0,
};

export function createInitialStudioState(): StudioState {
  return {
    wallpaperId: 'gradient:tahoe-dark',
    aspectRatio: '16:9',
    padding: 12,
    borderRadius: 16,
    shadowIntensity: 0.55,
    backgroundBlur: 0.1,
    showCursor: true,
    cursorSize: 3.0,
    cursorSmoothing: 0.67,
    cursorSway: 0.4,
    cursorClickStyle: 'ring',
    cursorClickBounce: 2.5,
    zoomEasing: 'recordly',
    zoomMotionBlur: 0.35,
    connectZooms: true,
    webcamEnabled: true,
    webcamShape: 'circle',
    webcamSize: 44,
    webcamRoundness: 20,
    captionsEnabled: true,
    captionFontSize: 28,
    clipRegions: [
      {id: 'clip-1', startMs: 0, endMs: 16000, sourceStartMs: 0, speed: 1},
    ],
    zoomRegions: [
      {id: 'zoom-1', startMs: 2200, endMs: 6500, depth: 3, focus: {cx: 0.64, cy: 0.42}},
      {id: 'zoom-2', startMs: 9200, endMs: 13200, depth: 4, focus: {cx: 0.34, cy: 0.58}},
    ],
    annotationRegions: [
      {
        id: 'ann-1',
        startMs: 3000,
        endMs: 7000,
        type: 'text',
        text: 'Zero-copy WGC capture',
        x: 64,
        y: 13,
        width: 32,
        height: 9,
      },
    ],
    autoCaptions: [
      {id: 'cue-1', startMs: 500, endMs: 4200, text: 'Recording smoothly at 60 FPS on Windows 10'},
      {id: 'cue-2', startMs: 4500, endMs: 9000, text: 'Spring-eased zooms & smoothed vector cursors'},
      {id: 'cue-3', startMs: 9300, endMs: 15200, text: 'Export crisp MP4 or palette-optimized GIF offline'},
    ],
  };
}

export function trimsToClips(trims: TrimRegion[], totalDurationMs: number): ClipRegion[] {
  if (totalDurationMs <= 0) return [];
  if (trims.length === 0) {
    return [{id: 'clip-1', startMs: 0, endMs: totalDurationMs, sourceStartMs: 0, speed: 1}];
  }
  const sorted = [...trims].sort((a, b) => a.startMs - b.startMs);
  const clips: ClipRegion[] = [];
  let cursor = 0;
  let idx = 1;
  for (const t of sorted) {
    const start = Math.max(0, Math.min(totalDurationMs, t.startMs));
    const end = Math.max(0, Math.min(totalDurationMs, t.endMs));
    if (start > cursor) {
      clips.push({id: `clip-${idx++}`, startMs: cursor, endMs: start, sourceStartMs: cursor, speed: 1});
    }
    cursor = Math.max(cursor, end);
  }
  if (cursor < totalDurationMs) {
    clips.push({id: `clip-${idx++}`, startMs: cursor, endMs: totalDurationMs, sourceStartMs: cursor, speed: 1});
  }
  return clips;
}

export function clipsToTrims(clips: ClipRegion[], totalDurationMs: number): TrimRegion[] {
  if (clips.length === 0 || totalDurationMs <= 0) return [];
  const spans = clips
    .map((c) => {
      const s = c.sourceStartMs ?? c.startMs;
      return {startMs: s, endMs: s + Math.max(0, c.endMs - c.startMs)};
    })
    .filter((s) => s.endMs > s.startMs)
    .sort((a, b) => a.startMs - b.startMs);

  const trims: TrimRegion[] = [];
  let cursor = 0;
  let idx = 1;
  for (const span of spans) {
    if (span.startMs > cursor) {
      trims.push({id: `trim-gap-${idx++}`, startMs: cursor, endMs: Math.min(totalDurationMs, span.startMs)});
    }
    cursor = Math.max(cursor, span.endMs);
  }
  if (cursor < totalDurationMs) {
    trims.push({id: `trim-gap-${idx++}`, startMs: cursor, endMs: totalDurationMs});
  }
  return trims;
}

export function totalOutputDurationMs(clips: ClipRegion[], fallbackMs = 16000): number {
  if (clips.length === 0) return fallbackMs;
  return clips.reduce((acc, c) => acc + Math.max(0, c.endMs - c.startMs) / Math.max(0.1, c.speed), 0);
}

export function splitClipAt(clips: ClipRegion[], outputMs: number, nextId: string): ClipRegion[] | null {
  const MIN_MS = 250;
  let outCursor = 0;
  const result: ClipRegion[] = [];
  let didSplit = false;

  for (const clip of clips) {
    const speed = Math.max(0.1, clip.speed);
    const srcDur = Math.max(0, clip.endMs - clip.startMs);
    const outDur = srcDur / speed;
    const outEnd = outCursor + outDur;

    if (!didSplit && outputMs > outCursor + MIN_MS && outputMs < outEnd - MIN_MS) {
      const localOut = outputMs - outCursor;
      const srcDelta = localOut * speed;
      const splitPt = clip.startMs + srcDelta;
      const baseSrc = clip.sourceStartMs ?? clip.startMs;

      result.push({
        id: clip.id,
        startMs: clip.startMs,
        endMs: splitPt,
        sourceStartMs: baseSrc,
        speed: clip.speed,
      });
      result.push({
        id: nextId,
        startMs: splitPt,
        endMs: clip.endMs,
        sourceStartMs: baseSrc + srcDelta,
        speed: clip.speed,
      });
      didSplit = true;
    } else {
      result.push(clip);
    }
    outCursor = outEnd;
  }

  return didSplit ? result : null;
}

export function evalEasing(easing: ZoomTransitionEasing, rawT: number): number {
  const t = Math.max(0, Math.min(1, rawT));
  switch (easing) {
    case 'linear':
      return t;
    case 'recordly':
      return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
    case 'glide':
      return 1 - Math.pow(1 - t, 4);
    case 'smooth':
      return t * t * (3 - 2 * t);
    case 'snappy':
      return t === 1 ? 1 : 1 - Math.pow(2, -10 * t);
  }
}

export function evaluateCameraAt(
  state: StudioState,
  timeMs: number,
): {scale: number; focusX: number; focusY: number} {
  let bestScale = 1;
  let bestFx = 0.5;
  let bestFy = 0.5;
  const inDur = 1100;
  const outDur = 850;

  for (const z of state.zoomRegions) {
    const enterStart = Math.max(0, z.startMs - 350);
    const enterEnd = Math.min(z.endMs, enterStart + inDur);
    const exitStart = Math.max(enterEnd, z.endMs - outDur * 0.5);
    const exitEnd = z.endMs + outDur * 0.5;
    if (timeMs < enterStart || timeMs > exitEnd) continue;

    let w = 1;
    if (timeMs < enterEnd) {
      w = evalEasing(state.zoomEasing, (timeMs - enterStart) / Math.max(1, enterEnd - enterStart));
    } else if (timeMs > exitStart) {
      w = 1 - evalEasing(state.zoomEasing, (timeMs - exitStart) / Math.max(1, exitEnd - exitStart));
    }

    const target = ZOOM_DEPTH_SCALES[z.depth];
    const scale = 1 + (target - 1) * w;
    if (scale > bestScale) {
      bestScale = scale;
      bestFx = 0.5 + (z.focus.cx - 0.5) * w;
      bestFy = 0.5 + (z.focus.cy - 0.5) * w;
    }
  }

  return {scale: bestScale, focusX: bestFx, focusY: bestFy};
}

export function evaluateDemoCursorAt(
  timeMs: number,
  durationMs: number,
): {x: number; y: number; clickProgress: number | null; clickX: number; clickY: number} {
  const phase = (timeMs / Math.max(1000, durationMs)) * Math.PI * 2;
  const x = 0.5 + 0.24 * Math.cos(phase - 0.6);
  const y = 0.48 + 0.16 * Math.sin(phase * 1.5);
  const clicks = [
    {t: 2600, x: 0.64, y: 0.42},
    {t: 9500, x: 0.34, y: 0.58},
  ];
  for (const c of clicks) {
    const dt = timeMs - c.t;
    if (dt >= 0 && dt <= 550) {
      return {x, y, clickProgress: dt / 550, clickX: c.x, clickY: c.y};
    }
  }
  return {x, y, clickProgress: null, clickX: x, clickY: y};
}

export function estimateExportSizeMB(
  format: ExportFormat,
  quality: ExportQuality,
  width: number,
  height: number,
  fps: number,
  durationMs: number,
): number {
  const secs = Math.max(0.5, durationMs / 1000);
  const pixelScale = (width * height) / (1920 * 1080);
  if (format === 'mp4') {
    const mbpsMap: Record<ExportQuality, number> = {
      draft: 4.0,
      standard: 8.5,
      high: 14.0,
      studio: 22.0,
    };
    const bytes = ((mbpsMap[quality] * 1_000_000 * Math.sqrt(pixelScale) * Math.sqrt(fps / 60)) / 8) * secs;
    return bytes / (1024 * 1024);
  }
  const gifFps = Math.min(30, fps);
  const bytes = width * height * 0.045 * gifFps * secs;
  return bytes / (1024 * 1024);
}

export function formatSrt(cues: CaptionCue[]): string {
  const fmt = (ms: number) => {
    const total = Math.max(0, Math.round(ms));
    const m = total % 1000;
    const s = Math.floor(total / 1000) % 60;
    const min = Math.floor(total / 60000) % 60;
    const h = Math.floor(total / 3600000);
    return `${String(h).padStart(2, '0')}:${String(min).padStart(2, '0')}:${String(s).padStart(2, '0')},${String(m).padStart(3, '0')}`;
  };
  return cues.map((c, idx) => `${idx + 1}\n${fmt(c.startMs)} --> ${fmt(c.endMs)}\n${c.text.trim()}\n`).join('\n');
}

export interface RecordlyMigrationResult {
  ok: true;
  sourceVersion: number;
  migratedTrimCount: number;
  clipCount: number;
  zoomCount: number;
  preservedUnknownKeys: string[];
  migratedJson: string;
  parsedProject: Record<string, unknown>;
}

export interface RecordlyMigrationError {
  ok: false;
  error: string;
}

const KNOWN_EDITOR_KEYS = new Set([
  'wallpaper',
  'shadowIntensity',
  'backgroundBlur',
  'zoomMotionBlur',
  'connectZooms',
  'showCursor',
  'cursorSize',
  'cursorSmoothing',
  'cursorStyle',
  'borderRadius',
  'padding',
  'cropRegion',
  'zoomRegions',
  'trimRegions',
  'clipRegions',
  'speedRegions',
  'annotationRegions',
  'audioRegions',
  'autoCaptions',
  'autoCaptionSettings',
  'webcam',
  'aspectRatio',
]);

export function migrateRecordlyJson(
  rawJson: string,
  fallbackDurationMs = 15000,
): RecordlyMigrationResult | RecordlyMigrationError {
  if (!rawJson.trim()) {
    return {ok: false, error: 'Project JSON input cannot be empty.'};
  }
  let parsed: Record<string, unknown>;
  try {
    const value = JSON.parse(rawJson);
    if (!value || typeof value !== 'object' || Array.isArray(value)) {
      return {ok: false, error: 'Root JSON value must be an object.'};
    }
    parsed = value as Record<string, unknown>;
  } catch (err) {
    return {ok: false, error: `Invalid JSON syntax: ${(err as Error).message}`};
  }

  const version = typeof parsed.version === 'number' ? parsed.version : 1;
  if (version < 1 || version > 10) {
    return {ok: false, error: `Unsupported project version: ${version}. Expected 1–10.`};
  }

  const videoPath = typeof parsed.videoPath === 'string' ? parsed.videoPath.trim() : '';
  if (!videoPath) {
    return {ok: false, error: 'Missing required "videoPath" string in .recordly project.'};
  }

  const editor =
    parsed.editor && typeof parsed.editor === 'object' && !Array.isArray(parsed.editor)
      ? ({...(parsed.editor as Record<string, unknown>)})
      : {};

  const trims = Array.isArray(editor.trimRegions) ? (editor.trimRegions as TrimRegion[]) : [];
  let clips = Array.isArray(editor.clipRegions) ? (editor.clipRegions as ClipRegion[]) : [];
  let migratedTrimCount = 0;

  if (clips.length === 0) {
    const inferredDur = Math.max(
      fallbackDurationMs,
      ...trims.map((t) => Number(t.endMs) || 0),
    );
    clips = trimsToClips(trims, inferredDur);
    migratedTrimCount = trims.length;
  }

  const preservedUnknownKeys = Object.keys(editor).filter((k) => !KNOWN_EDITOR_KEYS.has(k));
  const upgraded = {
    ...parsed,
    version: 2,
    videoPath,
    editor: {
      ...editor,
      clipRegions: clips,
      trimRegions: clipsToTrims(clips, Math.max(fallbackDurationMs, ...clips.map((c) => c.endMs))),
    },
  };

  return {
    ok: true,
    sourceVersion: version,
    migratedTrimCount,
    clipCount: clips.length,
    zoomCount: Array.isArray(editor.zoomRegions) ? editor.zoomRegions.length : 0,
    preservedUnknownKeys,
    migratedJson: JSON.stringify(upgraded, null, 2),
    parsedProject: upgraded,
  };
}
