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
    <div className="min-h-screen h-screen flex flex-col bg-[#F4F4F5] dark:bg-[#09090B] text-zinc-950 dark:text-zinc-100">
      {/* Strict 3-Zone Top Bar Contract in Sharp Boxed Style */}
      <header className="flex items-center justify-between gap-8 px-6 h-13 bg-white dark:bg-[#09090B] border-b border-zinc-300 dark:border-[#26262C] shrink-0">
        <a
          href="#studio"
          onClick={(e) => {
            e.preventDefault();
            setActiveTab('studio');
          }}
          className="text-base font-bold font-mono tracking-wider text-zinc-950 dark:text-white whitespace-nowrap shrink-0"
        >
          RECORA
        </a>

        <nav className="flex items-center gap-6 overflow-x-auto" aria-label="Primary">
          {navItems.map((item) => {
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setActiveTab(item.id)}
                className={`py-1 text-xs font-mono font-medium tracking-wide transition-colors whitespace-nowrap shrink-0 border-b-2 ${
                  active
                    ? 'text-zinc-950 dark:text-white border-zinc-950 dark:border-white'
                    : 'text-zinc-500 dark:text-zinc-400 border-transparent hover:text-zinc-950 dark:hover:text-white'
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
            className="px-4 py-2 text-xs font-mono font-semibold bg-zinc-950 hover:bg-zinc-800 text-white dark:bg-white dark:hover:bg-zinc-200 dark:text-zinc-950 transition-colors whitespace-nowrap shrink-0"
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
