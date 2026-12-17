import React, {useMemo, useState} from 'react';
import {AlertCircle, CheckCircle2, Download, Upload} from 'lucide-react';
import {migrateRecordlyJson} from '../utils/recordlyEngine';

const LEGACY_V1_SAMPLE = JSON.stringify(
  {
    version: 1,
    videoPath: 'C:\\Users\\Creator\\Videos\\Recordly\\product-demo.mp4',
    editor: {
      wallpaper: '/wallpapers/tahoe-light.jpg',
      shadowIntensity: 0.5,
      borderRadius: 16,
      cursorSize: 3.0,
      cursorSmoothing: 0.67,
      trimRegions: [
        {id: 'trim-1', startMs: 0, endMs: 1800},
        {id: 'trim-2', startMs: 7400, endMs: 9100},
      ],
      zoomRegions: [
        {id: 'zoom-1', startMs: 2400, endMs: 5600, depth: 3, focus: {cx: 0.42, cy: 0.58}},
      ],
      legacyCustomExtension: {preset: 'retro-border'},
    },
  },
  null,
  2,
);

const MODERN_V2_SAMPLE = JSON.stringify(
  {
    version: 2,
    projectId: 'recora-demo-02',
    videoPath: 'C:\\Users\\Creator\\Videos\\RecoRA\\release-walkthrough.mp4',
    editor: {
      wallpaper: 'gradient:windows-bloom',
      aspectRatio: '16:9',
      clipRegions: [
        {id: 'clip-1', startMs: 0, endMs: 6000, sourceStartMs: 0, speed: 1.0},
        {id: 'clip-2', startMs: 7500, endMs: 14000, sourceStartMs: 7500, speed: 1.5},
      ],
      zoomRegions: [
        {id: 'zoom-1', startMs: 1200, endMs: 4200, depth: 4, focus: {cx: 0.65, cy: 0.35}},
      ],
      autoCaptions: [
        {id: 'cue-1', startMs: 400, endMs: 3200, text: 'Lossless .recordly v2 project compatibility'},
      ],
    },
  },
  null,
  2,
);

export const MigratorView: React.FC = () => {
  const [inputJson, setInputJson] = useState<string>(LEGACY_V1_SAMPLE);

  const result = useMemo(() => migrateRecordlyJson(inputJson, 15000), [inputJson]);

  const handleFileUpload = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        setInputJson(reader.result);
      }
    };
    reader.readAsText(file);
  };

  const handleDownloadMigrated = () => {
    if (!result.ok) return;
    const blob = new Blob([result.migratedJson], {type: 'application/json'});
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'migrated-v2.recordly';
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="flex-1 overflow-y-auto bg-[#F8FAFC] dark:bg-[#0E1015] p-6">
      <div className="max-w-6xl mx-auto space-y-6">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div className="space-y-1">
            <h1 className="text-xl font-semibold text-slate-900 dark:text-white">
              Recordly Project Validator & Migrator
            </h1>
            <p className="text-sm text-slate-600 dark:text-slate-400">
              Test RecoRA&apos;s bidirectional{' '}
              <code className="font-mono text-xs px-1 py-0.5 rounded bg-slate-200/70 dark:bg-[#1F2430] text-slate-800 dark:text-slate-200">
                .recordly
              </code>{' '}
              JSON loader, automatic v1{' '}
              <code className="font-mono text-xs px-1 py-0.5 rounded bg-slate-200/70 dark:bg-[#1F2430] text-slate-800 dark:text-slate-200">
                trimRegions
              </code>{' '}
              →{' '}
              <code className="font-mono text-xs px-1 py-0.5 rounded bg-slate-200/70 dark:bg-[#1F2430] text-slate-800 dark:text-slate-200">
                clipRegions
              </code>{' '}
              conversion, and lossless unknown-field preservation.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => setInputJson(LEGACY_V1_SAMPLE)}
              className="px-3 py-1.5 text-xs font-medium rounded-md border border-slate-200 dark:border-[#2A3244] bg-white dark:bg-[#161922] text-slate-700 dark:text-slate-200 hover:border-blue-500 transition-colors"
            >
              Load Legacy v1 Sample
            </button>
            <button
              type="button"
              onClick={() => setInputJson(MODERN_V2_SAMPLE)}
              className="px-3 py-1.5 text-xs font-medium rounded-md border border-slate-200 dark:border-[#2A3244] bg-white dark:bg-[#161922] text-slate-700 dark:text-slate-200 hover:border-blue-500 transition-colors"
            >
              Load v2 Sample
            </button>
            <label className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-md border border-slate-200 dark:border-[#2A3244] bg-white dark:bg-[#161922] text-slate-700 dark:text-slate-200 hover:border-blue-500 cursor-pointer transition-colors">
              <Upload className="w-3.5 h-3.5" />
              Open .recordly File
              <input type="file" accept=".recordly,.recora,.json" onChange={handleFileUpload} className="sr-only" />
            </label>
          </div>
        </div>

        {/* Validation Result Banner */}
        {result.ok ? (
          <div
            data-testid="migrator-success-banner"
            className="flex flex-wrap items-center justify-between gap-4 p-4 rounded-lg bg-white dark:bg-[#161922] border border-emerald-500/40"
          >
            <div className="flex items-center gap-3 text-sm text-slate-800 dark:text-slate-100">
              <CheckCircle2 className="w-4 h-4 text-emerald-500 shrink-0" />
              <span>
                Valid{' '}
                <code className="font-mono text-xs px-1 py-0.5 rounded bg-slate-100 dark:bg-[#1F2430]">
                  .recordly
                </code>{' '}
                v{result.sourceVersion} project ·{' '}
                <span className="font-mono tabular-nums">{result.clipCount}</span> clips ·{' '}
                <span className="font-mono tabular-nums">{result.zoomCount}</span> zooms ·{' '}
                <span className="font-mono tabular-nums">{result.migratedTrimCount}</span> legacy trims migrated
                {result.preservedUnknownKeys.length > 0 &&
                  ` · Preserved fields: ${result.preservedUnknownKeys.join(', ')}`}
              </span>
            </div>
            <button
              type="button"
              onClick={handleDownloadMigrated}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-md bg-blue-600 hover:bg-blue-700 text-white whitespace-nowrap"
            >
              <Download className="w-3.5 h-3.5" />
              Download v2 .recordly
            </button>
          </div>
        ) : (
          <div
            data-testid="migrator-error-banner"
            className="flex items-center gap-3 p-4 rounded-lg bg-red-50 dark:bg-red-950/30 border border-red-500/40 text-sm text-red-700 dark:text-red-300"
          >
            <AlertCircle className="w-4 h-4 shrink-0" />
            <span>{result.error}</span>
          </div>
        )}

        {/* Dual JSON Panes */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
          <div className="flex flex-col space-y-2">
            <label
              htmlFor="recordly-json-input"
              className="text-xs font-semibold text-slate-600 dark:text-slate-400"
            >
              Input .recordly JSON
            </label>
            <textarea
              id="recordly-json-input"
              value={inputJson}
              onChange={(e) => setInputJson(e.target.value)}
              spellCheck={false}
              rows={20}
              className="w-full p-4 text-xs leading-6 font-mono rounded-lg bg-white dark:bg-[#161922] border border-slate-200 dark:border-[#242B3A] text-slate-800 dark:text-slate-200 focus:outline-none focus:border-blue-500"
            />
          </div>

          <div className="flex flex-col space-y-2">
            <span className="text-xs font-semibold text-slate-600 dark:text-slate-400">
              RecoRA Normalized v2 Output (crates/recora-core parity)
            </span>
            <pre
              data-testid="migrator-output-json"
              className="flex-1 p-4 text-xs leading-6 font-mono rounded-lg bg-white dark:bg-[#161922] border border-slate-200 dark:border-[#242B3A] text-slate-800 dark:text-slate-200 overflow-auto max-h-[512px]"
            >
              <code>{result.ok ? result.migratedJson : '// Fix JSON validation errors to preview migrated output'}</code>
            </pre>
          </div>
        </div>
      </div>
    </div>
  );
};
