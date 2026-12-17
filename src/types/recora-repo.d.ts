declare module 'virtual:recora-repo' {
  export interface RepoFileEntry {
    path: string;
    content: string;
    bytes: number;
  }
  export const RECORA_REPO_FILES: RepoFileEntry[];
}
