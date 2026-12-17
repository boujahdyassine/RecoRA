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
    <div className="flex-1 grid grid-cols-1 lg:grid-cols-[310px_1fr] min-h-0">
      {/* Left File Tree Sidebar */}
      <aside className="flex flex-col bg-white dark:bg-[#161922] border-b lg:border-b-0 lg:border-r border-slate-200 dark:border-[#242B3A] min-h-0">
        <div className="p-4 border-b border-slate-200 dark:border-[#242B3A] space-y-3">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-sm font-semibold text-slate-900 dark:text-white truncate">
              RecoRA Rust Workspace
            </h2>
            <span className="text-xs font-mono tabular-nums text-slate-500 dark:text-slate-400 whitespace-nowrap shrink-0">
              {RECORA_REPO_FILES.length} files · {(totalBytes / 1024).toFixed(0)} KB
            </span>
          </div>
          <div className="relative">
            <Search className="w-3.5 h-3.5 text-slate-400 absolute left-2.5 top-1/2 -translate-y-1/2" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter crates, .rs, workflow..."
              aria-label="Filter repository files"
              className="w-full pl-8 pr-3 py-1.5 text-xs rounded-md bg-slate-50 dark:bg-[#0E1015] border border-slate-200 dark:border-[#2A3244] text-slate-900 dark:text-slate-100 placeholder:text-slate-400 focus:outline-none focus:border-blue-500"
            />
          </div>
        </div>

        <div className="flex-1 overflow-y-auto p-2 space-y-0.5 max-h-[360px] lg:max-h-none">
          {filteredFiles.length === 0 ? (
            <p className="p-4 text-xs text-slate-500 dark:text-slate-400">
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
                  className={`w-full flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-md text-left text-xs transition-colors ${
                    active
                      ? 'bg-blue-600 text-white'
                      : 'text-slate-700 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-[#1F2430]'
                  }`}
                >
                  <span className="inline-flex items-center gap-2 min-w-0">
                    <FileCode2 className="w-3.5 h-3.5 shrink-0 opacity-75" />
                    <span className="truncate font-mono">{file.path}</span>
                  </span>
                  <span
                    className={`font-mono text-[10px] tabular-nums shrink-0 ${
                      active ? 'text-blue-100' : 'text-slate-400'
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

      {/* Right Source Code Viewer */}
      <div className="flex flex-col min-h-0 bg-[#F8FAFC] dark:bg-[#0E1015]">
        <div className="flex flex-wrap items-center justify-between gap-3 px-5 py-3 bg-white dark:bg-[#161922] border-b border-slate-200 dark:border-[#242B3A]">
          <div className="min-w-0">
            <div className="text-sm font-mono font-medium text-slate-900 dark:text-white truncate">
              {activeFile?.path ?? 'Select a file'}
            </div>
            <div className="text-xs text-slate-500 dark:text-slate-400">
              Ready to push to GitHub · Compiles automatically via Windows 10 x64 Actions runner
            </div>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              onClick={handleCopy}
              disabled={!activeFile}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-md border border-slate-200 dark:border-[#2A3244] bg-white dark:bg-[#1F2430] text-slate-700 dark:text-slate-200 hover:border-blue-500 transition-colors whitespace-nowrap"
            >
              {copied ? <Check className="w-3.5 h-3.5 text-emerald-500" /> : <Copy className="w-3.5 h-3.5" />}
              {copied ? 'Copied' : 'Copy File'}
            </button>
            <button
              type="button"
              onClick={onDownloadZip}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-xs font-medium rounded-md border border-slate-200 dark:border-[#2A3244] bg-white dark:bg-[#1F2430] text-slate-700 dark:text-slate-200 hover:border-blue-500 transition-colors whitespace-nowrap"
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
              className="text-xs leading-6 font-mono text-slate-800 dark:text-slate-200 bg-white dark:bg-[#161922] border border-slate-200 dark:border-[#242B3A] rounded-lg p-5 overflow-x-auto"
            >
              <code>{activeFile.content}</code>
            </pre>
          ) : (
            <p className="text-sm text-slate-500">Select a file from the left tree to inspect its source.</p>
          )}
        </div>
      </div>
    </div>
  );
};
