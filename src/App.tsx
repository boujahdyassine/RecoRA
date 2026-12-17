import {useCallback, useEffect, useState} from 'react';
import {RECORA_REPO_FILES} from 'virtual:recora-repo';
import {ArchitectureView} from './components/ArchitectureView';
import {MigratorView} from './components/MigratorView';
import {RepositoryView} from './components/RepositoryView';
import {StudioView} from './components/StudioView';
import {StudioState, createInitialStudioState} from './utils/recordlyEngine';
import {createZipArchive} from './utils/zipBuilder';

type AppTab = 'studio' | 'repository' | 'migrator' | 'architecture';

export default function App() {
  const [activeTab, setActiveTab] = useState<AppTab>('studio');
  const [isDark, setIsDark] = useState<boolean>(true);
  const [studioState, setStudioState] = useState<StudioState>(() => createInitialStudioState());
  const [past, setPast] = useState<StudioState[]>([]);
  const [future, setFuture] = useState<StudioState[]>([]);

  // Keep <html> class synchronized for Tailwind v4 @custom-variant dark
  useEffect(() => {
    const root = document.documentElement;
    if (isDark) {
      root.classList.add('dark');
    } else {
      root.classList.remove('dark');
    }
  }, [isDark]);

  const handleChangeStudioState = useCallback(
    (next: StudioState, recordUndo = false) => {
      if (recordUndo) {
        setPast((p) => [...p.slice(-49), studioState]);
        setFuture([]);
      }
      setStudioState(next);
    },
    [studioState],
  );

  const handleUndo = useCallback(() => {
    setPast((p) => {
      if (p.length === 0) return p;
      const previous = p[p.length - 1];
      setFuture((f) => [studioState, ...f]);
      setStudioState(previous);
      return p.slice(0, -1);
    });
  }, [studioState]);

  const handleRedo = useCallback(() => {
    setFuture((f) => {
      if (f.length === 0) return f;
      const next = f[0];
      setPast((p) => [...p, studioState]);
      setStudioState(next);
      return f.slice(1);
    });
  }, [studioState]);

  const handleDownloadRepoZip = useCallback(() => {
    const bytes = createZipArchive(
      RECORA_REPO_FILES.map((f) => ({path: f.path, content: f.content})),
    );
    const blob = new Blob([bytes.buffer as ArrayBuffer], {type: 'application/zip'});
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'RecoRA-Windows10-Rust-Repository.zip';
    a.click();
    URL.revokeObjectURL(url);
  }, []);

  const navItems: Array<{id: AppTab; label: string}> = [
    {id: 'studio', label: 'Studio'},
    {id: 'repository', label: 'Repository'},
    {id: 'migrator', label: 'Migrator'},
    {id: 'architecture', label: 'Architecture'},
  ];

  return (
    <div className="min-h-screen h-screen flex flex-col bg-[#F8FAFC] dark:bg-[#0E1015] text-slate-900 dark:text-[#F3F4F6]">
      {/* Strict 3-Zone Top Bar Contract */}
      <header className="flex items-center justify-between gap-8 px-6 h-14 bg-white dark:bg-[#161922] border-b border-slate-200 dark:border-[#242B3A] shrink-0">
        <a
          href="#studio"
          onClick={(e) => {
            e.preventDefault();
            setActiveTab('studio');
          }}
          className="text-lg font-bold tracking-tight text-slate-900 dark:text-white whitespace-nowrap shrink-0"
        >
          RecoRA
        </a>

        <nav className="flex items-center gap-6 overflow-x-auto" aria-label="Primary">
          {navItems.map((item) => {
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setActiveTab(item.id)}
                className={`py-1 text-sm font-medium transition-colors whitespace-nowrap shrink-0 border-b-2 ${
                  active
                    ? 'text-slate-900 dark:text-white border-blue-600'
                    : 'text-slate-500 dark:text-slate-400 border-transparent hover:text-slate-900 dark:hover:text-white'
                }`}
              >
                {item.label}
              </button>
            );
          })}
        </nav>

        <div className="shrink-0">
          <button
            type="button"
            onClick={handleDownloadRepoZip}
            className="px-4 py-2 text-xs font-semibold rounded-md bg-blue-600 hover:bg-blue-700 text-white transition-colors whitespace-nowrap shrink-0"
          >
            Download Repo ZIP
          </button>
        </div>
      </header>

      {/* Main Content Surface */}
      <main className="flex-1 flex flex-col min-h-0">
        {activeTab === 'studio' && (
          <StudioView
            state={studioState}
            onChangeState={handleChangeStudioState}
            canUndo={past.length > 0}
            canRedo={future.length > 0}
            onUndo={handleUndo}
            onRedo={handleRedo}
            isDark={isDark}
            onToggleTheme={() => setIsDark((d) => !d)}
          />
        )}
        {activeTab === 'repository' && (
          <RepositoryView onDownloadZip={handleDownloadRepoZip} />
        )}
        {activeTab === 'migrator' && <MigratorView />}
        {activeTab === 'architecture' && (
          <ArchitectureView onDownloadZip={handleDownloadRepoZip} />
        )}
      </main>
    </div>
  );
}
