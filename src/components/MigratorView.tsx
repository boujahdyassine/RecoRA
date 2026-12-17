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
    <div className="flex-1 overflow-y-auto bg-[#F4F4F5] dark:bg-[#09090B] p-6">
      <div className="max-w-6xl mx-auto space-y-6">
        <div className="flex flex-wrap items-end justify-between gap-4 pb-4 border-b border-zinc-300 dark:border-[#26262C]">
          <div className="space-y-1">
            <h1 className="text-lg font-semibold text-zinc-950 dark:text-white">
              <span className="font-mono text-red-500 text-sm mr-2.5">01</span>
              Recordly Project Validator & Migrator
            </h1>
            <p className="text-xs text-zinc-600 dark:text-zinc-400">
              Validate bidirectional <code className="font-mono text-zinc-900 dark:text-zinc-200">.recordly</code> files, convert legacy v1 trimRegions into v2 clipRegions, and verify lossless field preservation.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => setInputJson(LEGACY_V1_SAMPLE)}
              className="px-3 py-1.5 text-xs font-mono border border-zinc-300 dark:border-[#26262C] bg-white dark:bg-[#111113] text-zinc-800 dark:text-zinc-200 hover:border-zinc-950 dark:hover:border-white transition-colors"
            >
              Load Legacy v1 Sample
            </button>
            <button
              type="button"
              onClick={() => setInputJson(MODERN_V2_SAMPLE)}
              className="px-3 py-1.5 text-xs font-mono border border-zinc-300 dark:border-[#26262C] bg-white dark:bg-[#111113] text-zinc-800 dark:text-zinc-200 hover:border-zinc-950 dark:hover:border-white transition-colors"
            >
              Load v2 Sample
            </button>
            <label className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-mono border border-zinc-300 dark:border-[#26262C] bg-white dark:bg-[#111113] text-zinc-800 dark:text-zinc-200 hover:border-zinc-950 dark:hover:border-white cursor-pointer transition-colors">
              <Upload className="w-3.5 h-3.5" />
              Open .recordly File
              <input type="file" accept=".recordly,.recora,.json" onChange={handleFileUpload} className="sr-only" />
            </label>
          </div>
        </div>

        {/* Validation Result Box */}
        {result.ok ? (
          <div
            data-testid="migrator-success-banner"
            className="flex flex-wrap items-center justify-between gap-4 p-4 bg-white dark:bg-[#111113] border border-emerald-600/50"
          >
            <div className="flex items-center gap-3 text-xs font-mono text-zinc-800 dark:text-zinc-100">
              <CheckCircle2 className="w-4 h-4 text-emerald-500 shrink-0" />
              <span>
                Valid .recordly v{result.sourceVersion} ·{' '}
                <span className="tabular-nums">{result.clipCount}</span> clips ·{' '}
                <span className="tabular-nums">{result.zoomCount}</span> zooms ·{' '}
                <span className="tabular-nums">{result.migratedTrimCount}</span> legacy trims migrated
                {result.preservedUnknownKeys.length > 0 &&
                  ` · Preserved fields: ${result.preservedUnknownKeys.join(', ')}`}
              </span>
            </div>
            <button
              type="button"
              onClick={handleDownloadMigrated}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 text-xs font-mono font-semibold bg-zinc-950 hover:bg-zinc-800 text-white dark:bg-white dark:hover:bg-zinc-200 dark:text-zinc-950 whitespace-nowrap"
            >
              <Download className="w-3.5 h-3.5" />
              Download v2 .recordly
            </button>
          </div>
        ) : (
          <div
            data-testid="migrator-error-banner"
            className="flex items-center gap-3 p-4 bg-red-50 dark:bg-[#1F0E10] border border-red-500/60 text-xs font-mono text-red-700 dark:text-red-400"
          >
            <AlertCircle className="w-4 h-4 shrink-0" />
            <span>{result.error}</span>
          </div>
        )}

        {/* Dual Boxed JSON Panes */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <div className="flex flex-col space-y-2">
            <label
              htmlFor="recordly-json-input"
              className="text-xs font-mono text-zinc-600 dark:text-zinc-400"
            >
              <span className="text-red-500 mr-2">02</span>
              Input .recordly JSON
            </label>
            <textarea
              id="recordly-json-input"
              value={inputJson}
              onChange={(e) => setInputJson(e.target.value)}
              spellCheck={false}
              rows={20}
              className="w-full p-4 text-xs leading-6 font-mono bg-white dark:bg-[#111113] border border-zinc-300 dark:border-[#26262C] text-zinc-800 dark:text-zinc-200 focus:outline-none focus:border-zinc-950 dark:focus:border-white"
            />
          </div>

          <div className="flex flex-col space-y-2">
            <span className="text-xs font-mono text-zinc-600 dark:text-zinc-400">
              <span className="text-red-500 mr-2">03</span>
              Normalized v2 Output (recora-core parity)
            </span>
            <pre
              data-testid="migrator-output-json"
              className="flex-1 p-4 text-xs leading-6 font-mono bg-white dark:bg-[#111113] border border-zinc-300 dark:border-[#26262C] text-zinc-800 dark:text-zinc-200 overflow-auto max-h-[512px]"
            >
              <code>{result.ok ? result.migratedJson : 'Fix JSON validation errors to preview migrated output.'}</code>
            </pre>
          </div>
        </div>
      </div>
    </div>
  );
};
