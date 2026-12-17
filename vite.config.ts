import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import fs from 'fs';
import path from 'path';
import {defineConfig} from 'vite';

interface RepoFileEntry {
  path: string;
  content: string;
  bytes: number;
}

const RUST_ONLY_GITIGNORE = `/target/
**/*.rs.bk
*.pdb
/dist/
.recora/
.DS_Store
*.log
`;

function collectRecoraRepoFiles(rootDir: string): RepoFileEntry[] {
  const entries: RepoFileEntry[] = [];

  const addFile = (relPath: string, overrideContent?: string) => {
    const abs = path.resolve(rootDir, relPath);
    if (overrideContent !== undefined) {
      entries.push({
        path: relPath,
        content: overrideContent,
        bytes: Buffer.byteLength(overrideContent, 'utf8'),
      });
      return;
    }
    if (fs.existsSync(abs) && fs.statSync(abs).isFile()) {
      const content = fs.readFileSync(abs, 'utf8');
      entries.push({
        path: relPath.replace(/\\/g, '/'),
        content,
        bytes: Buffer.byteLength(content, 'utf8'),
      });
    }
  };

  const walkDir = (relDir: string) => {
    const abs = path.resolve(rootDir, relDir);
    if (!fs.existsSync(abs)) return;
    for (const dirent of fs.readdirSync(abs, {withFileTypes: true})) {
      const childRel = path.posix.join(relDir, dirent.name);
      if (dirent.isDirectory()) {
        if (dirent.name === 'target' || dirent.name === 'node_modules') continue;
        walkDir(childRel);
      } else if (dirent.isFile()) {
        addFile(childRel);
      }
    }
  };

  addFile('Cargo.toml');
  addFile('.github/workflows/build.yml');
  addFile('.gitignore', RUST_ONLY_GITIGNORE);
  addFile('README.md');
  addFile('ARCHITECTURE.md');
  addFile('CHECKLIST.md');
  addFile('LICENSE');
  addFile('THIRD_PARTY_NOTICES.md');
  walkDir('crates');

  return entries.sort((a, b) => a.path.localeCompare(b.path));
}

export default defineConfig(() => {
  const virtualId = 'virtual:recora-repo';
  const resolvedVirtualId = '\0' + virtualId;

  return {
    plugins: [
      react(),
      tailwindcss(),
      {
        name: 'recora-repo-virtual-module',
        resolveId(id) {
          if (id === virtualId) return resolvedVirtualId;
          return null;
        },
        load(id) {
          if (id === resolvedVirtualId) {
            const files = collectRecoraRepoFiles(__dirname);
            return `export const RECORA_REPO_FILES = ${JSON.stringify(files)};`;
          }
          return null;
        },
      },
      // Copies src/assets into dist/ so root-relative URLs still resolve in production builds.
      {
        name: 'copy-unbundled-src-assets',
        apply: 'build',
        closeBundle(error?: Error): void {
          if (error) return;
          const distDir = path.resolve(__dirname, 'dist');
          const srcAssets = path.resolve(__dirname, 'src/assets');
          const distAssets = path.resolve(distDir, 'src/assets');
          if (fs.existsSync(distDir) && fs.existsSync(srcAssets)) {
            fs.cpSync(srcAssets, distAssets, {recursive: true, force: true});
          }
        },
      },
    ],
    optimizeDeps: {
      include: ['react', 'react-dom', 'react-dom/client', 'lucide-react'],
    },
    resolve: {
      dedupe: ['react', 'react-dom'],
      alias: {
        '@': path.resolve(__dirname, '.'),
      },
    },
    server: {
      hmr: process.env.DISABLE_HMR !== 'true',
      watch: process.env.DISABLE_HMR === 'true' ? null : {},
    },
  };
});
