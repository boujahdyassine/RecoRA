import test from 'node:test';
import assert from 'node:assert/strict';
import {
  clipsToTrims,
  createInitialStudioState,
  estimateExportSizeMB,
  evaluateCameraAt,
  formatSrt,
  migrateRecordlyJson,
  splitClipAt,
  trimsToClips,
} from './recordlyEngine';
import {createZipArchive} from './zipBuilder';

test('trimsToClips and clipsToTrims form an exact complement round-trip', () => {
  const trims = [
    {id: 't1', startMs: 0, endMs: 2000},
    {id: 't2', startMs: 8000, endMs: 10000},
  ];
  const clips = trimsToClips(trims, 15000);
  assert.equal(clips.length, 2);
  assert.equal(clips[0].startMs, 2000);
  assert.equal(clips[0].endMs, 8000);
  assert.equal(clips[1].startMs, 10000);
  assert.equal(clips[1].endMs, 15000);

  const back = clipsToTrims(clips, 15000);
  assert.equal(back.length, 2);
  assert.equal(back[0].startMs, 0);
  assert.equal(back[0].endMs, 2000);
  assert.equal(back[1].startMs, 8000);
  assert.equal(back[1].endMs, 10000);
});

test('splitClipAt divides a clip accurately at playhead preserving speed', () => {
  const clips = [{id: 'clip-1', startMs: 0, endMs: 10000, sourceStartMs: 0, speed: 2}];
  // Output duration is 5000ms; splitting at 2500ms output should split at 5000ms source
  const split = splitClipAt(clips, 2500, 'clip-2');
  assert.ok(split);
  assert.equal(split.length, 2);
  assert.equal(split[0].endMs, 5000);
  assert.equal(split[1].startMs, 5000);
  assert.equal(split[1].sourceStartMs, 5000);
  assert.equal(split[1].speed, 2);
});

test('evaluateCameraAt smoothly interpolates into zoom region target scale', () => {
  const state = createInitialStudioState();
  const idle = evaluateCameraAt(state, 200);
  assert.equal(idle.scale, 1);

  const active = evaluateCameraAt(state, 4000);
  assert.ok(Math.abs(active.scale - 1.8) < 0.01);
  assert.ok(Math.abs(active.focusX - 0.64) < 0.01);
});

test('migrateRecordlyJson migrates v1 trimRegions and rejects invalid inputs', () => {
  const legacy = JSON.stringify({
    version: 1,
    videoPath: 'C:\\Videos\\capture.mp4',
    editor: {
      trimRegions: [{id: 't1', startMs: 1000, endMs: 3000}],
      customExtensionMeta: {enabled: true},
    },
  });
  const ok = migrateRecordlyJson(legacy, 12000);
  assert.equal(ok.ok, true);
  if (ok.ok) {
    assert.equal(ok.sourceVersion, 1);
    assert.equal(ok.migratedTrimCount, 1);
    assert.equal(ok.clipCount, 2);
    assert.deepEqual(ok.preservedUnknownKeys, ['customExtensionMeta']);
  }

  const missingPath = migrateRecordlyJson('{"version": 2, "videoPath": "", "editor": {}}');
  assert.equal(missingPath.ok, false);

  const badJson = migrateRecordlyJson('{not-valid');
  assert.equal(badJson.ok, false);
});

test('formatSrt and estimateExportSizeMB produce valid outputs', () => {
  const srt = formatSrt([{id: 'c1', startMs: 1250, endMs: 3500, text: 'Hello RecoRA'}]);
  assert.ok(srt.includes('00:00:01,250 --> 00:00:03,500'));
  assert.ok(srt.includes('Hello RecoRA'));

  const mb = estimateExportSizeMB('mp4', 'high', 1920, 1080, 60, 10000);
  assert.ok(mb > 10 && mb < 25);
});

test('createZipArchive writes valid ZIP local header and EOCD signature', () => {
  const zip = createZipArchive([
    {path: 'Cargo.toml', content: '[workspace]\n'},
    {path: 'README.md', content: '# RecoRA\n'},
  ]);
  const view = new DataView(zip.buffer, zip.byteOffset, zip.byteLength);
  // PK\x03\x04 local file header signature
  assert.equal(view.getUint32(0, true), 0x04034b50);
  // PK\x05\x06 EOCD signature at last 22 bytes
  assert.equal(view.getUint32(zip.length - 22, true), 0x06054b50);
  // Entry count = 2
  assert.equal(view.getUint16(zip.length - 12, true), 2);
});
