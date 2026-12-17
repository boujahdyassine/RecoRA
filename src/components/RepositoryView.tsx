import React, {useMemo, useState} from 'react';
import {Check, Copy, Download, FileCode2, Search} from 'lucide-react';
import {RECORA_REPO_FILES} from 'virtual:recora-repo';

interface RepositoryViewProps {
  onDownloadZip: () => void;
}

export const RepositoryView: React.FC<RepositoryViewProps> = ({onDownloadZip}) => {
  const [search, setSearch] = useState('');
  const [selectedPath, setSelectedPath] = useState<string>(
    RECORA_REPO_FILES.find((f) => f.path === 'Cargo.toml')?.path ??
      RECORA_REPO_FILES[0]?.path ??
      '',
  );
  const [copied, setCopied] = useState(false);

  const filteredFiles = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return RECORA_REPO_FILES;
    return RECORA_REPO_FILES.filter((f) => f.path.toLowerCase().includes(q));
  }, [search]);

  const activeFile = useMemo(
    () =>
      RECORA_REPO_FILES.find((f) => f.path === selectedPath) ??
      filteredFiles[0] ??
      null,
    [selectedPath, filteredFiles],
  );

  const totalBytes = useMemo(
    () => RECORA_REPO_FILES.reduce((sum, f) => sum + f.bytes, 0),
    [],
  );

  const handleCopy = async () => {
    if (!activeFile) return;
    try {
      await navigator.clipboard.writeText(activeFile.content);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard may be restricted in headless contexts
    }
  };

  return (
    <div className="flex-1 grid grid-cols-1 lg:grid-cols-[320px_1fr] min-h-0 bg-[#F4F4F5] dark:bg-[#09090B]">
      {/* Left Boxed File Tree Sidebar */}
      <aside className="flex flex-col bg-white dark:bg-[#111113] border-b lg:border-b-0 lg:border-r border-zinc-300 dark:border-[#26262C] min-h-0">
        <div className="p-4 border-b border-zinc-300 dark:border-[#26262C] space-y-3">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-xs font-mono font-semibold text-zinc-950 dark:text-white truncate">
              <span className="text-red-500 mr-2">01</span>
              Rust Workspace
            </h2>
            <span className="text-[11px] font-mono tabular-nums text-zinc-500 dark:text-zinc-400 whitespace-nowrap shrink-0">
              {RECORA_REPO_FILES.length} files · {(totalBytes / 1024).toFixed(0)} KB
            </span>
          </div>
          <div className="relative">
            <Search className="w-3.5 h-3.5 text-zinc-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter crates, .rs, workflow..."
              aria-label="Filter repository files"
              className="w-full pl-8 pr-3 py-1.5 text-xs font-mono bg-zinc-50 dark:bg-[#09090B] border border-zinc-300 dark:border-[#26262C] text-zinc-950 dark:text-zinc-100 placeholder:text-zinc-500 focus:outline-none focus:border-zinc-950 dark:focus:border-white"
            />
          </div>
        </div>

        <div className="flex-1 overflow-y-auto p-2 space-y-0.5 max-h-[360px] lg:max-h-none">
          {filteredFiles.length === 0 ? (
            <p className="p-4 text-xs font-mono text-zinc-500 dark:text-zinc-400">
              No matching files found in workspace.
            </p>
          ) : (
            filteredFiles.map((file) => {
              const active = activeFile?.path === file.path;
              return (
                <button
                  key={file.path}
                  type="button"
                  onClick={() => setSelectedPath(file.path)}
                  className={`w-full flex items-center justify-between gap-2 px-2.5 py-1.5 text-left text-xs border transition-colors ${
                    active
                      ? 'bg-zinc-950 text-white border-zinc-950 dark:bg-white dark:text-zinc-950 dark:border-white font-semibold'
                      : 'border-transparent text-zinc-700 dark:text-zinc-300 hover:bg-zinc-100 dark:hover:bg-[#18181B] hover:border-zinc-300 dark:hover:border-[#26262C]'
                  }`}
                >
                  <span className="inline-flex items-center gap-2 min-w-0">
                    <FileCode2 className="w-3.5 h-3.5 shrink-0 opacity-75" />
                    <span className="truncate font-mono">{file.path}</span>
                  </span>
                  <span
                    className={`font-mono text-[10px] tabular-nums shrink-0 ${
                      active ? 'opacity-80' : 'text-zinc-500'
                    }`}
                  >
                    {(file.bytes / 1024).toFixed(1)}k
                  </span>
                </button>
              );
            })
          )}
        </div>
      </aside>

      {/* Right Boxed Source Viewer */}
      <div className="flex flex-col min-h-0 bg-[#F4F4F5] dark:bg-[#09090B]">
        <div className="flex flex-wrap items-center justify-between gap-3 px-5 py-3 bg-white dark:bg-[#111113] border-b border-zinc-300 dark:border-[#26262C]">
          <div className="min-w-0">
            <div className="text-sm font-mono font-semibold text-zinc-950 dark:text-white truncate">
              {activeFile?.path ?? 'Select a file'}
            </div>
            <div className="text-xs text-zinc-500 dark:text-zinc-400">
              Windows 10 x64 Cargo workspace · Automated GitHub Actions release artifact
            </div>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              onClick={handleCopy}
              disabled={!activeFile}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-mono border border-zinc-300 dark:border-[#26262C] bg-white dark:bg-[#111113] text-zinc-800 dark:text-zinc-200 hover:border-zinc-950 dark:hover:border-white transition-colors whitespace-nowrap"
            >
              {copied ? <Check className="w-3.5 h-3.5 text-emerald-500" /> : <Copy className="w-3.5 h-3.5" />}
              {copied ? 'Copied' : 'Copy File'}
            </button>
            <button
              type="button"
              onClick={onDownloadZip}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-mono font-semibold bg-zinc-950 hover:bg-zinc-800 text-white dark:bg-white dark:hover:bg-zinc-200 dark:text-zinc-950 transition-colors whitespace-nowrap"
            >
              <Download className="w-3.5 h-3.5" />
              Export ZIP
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-auto p-5">
          {activeFile ? (
            <pre
              data-testid="repo-code-viewer"
              className="text-xs leading-6 font-mono text-zinc-800 dark:text-zinc-200 bg-white dark:bg-[#111113] border border-zinc-300 dark:border-[#26262C] p-5 overflow-x-auto"
            >
              <code>{activeFile.content}</code>
            </pre>
          ) : (
            <p className="text-sm text-zinc-500">Select a file from the left tree to inspect its source.</p>
          )}
        </div>
      </div>
    </div>
  );
};
