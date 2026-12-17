//! Local recordings & project library indexer with folder grouping.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingEntry {
    pub id: String,
    pub title: String,
    pub project_path: Option<PathBuf>,
    pub video_path: PathBuf,
    pub thumbnail_path: Option<PathBuf>,
    pub duration_ms: f64,
    pub width: u32,
    pub height: u32,
    pub file_size_bytes: u64,
    pub folder: Option<String>,
    pub created_at: DateTime<Utc>,
    pub modified_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingLibrary {
    pub folders: Vec<String>,
    pub entries: Vec<RecordingEntry>,
}

impl RecordingLibrary {
    pub fn scan_directory(dir: &Path) -> Self {
        let mut library = Self::default();
        let Ok(read_dir) = fs::read_dir(dir) else {
            return library;
        };

        for entry in read_dir.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();

            if !matches!(ext.as_str(), "recordly" | "recora" | "mp4" | "webm" | "mov" | "mkv") {
                continue;
            }

            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            let modified = meta
                .modified()
                .map(DateTime::<Utc>::from)
                .unwrap_or_else(|_| Utc::now());
            let created = meta
                .created()
                .map(DateTime::<Utc>::from)
                .unwrap_or(modified);
            let title = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled Recording")
                .to_string();

            let is_project = matches!(ext.as_str(), "recordly" | "recora");
            library.entries.push(RecordingEntry {
                id: uuid::Uuid::new_v4().to_string(),
                title,
                project_path: if is_project { Some(path.clone()) } else { None },
                video_path: path,
                thumbnail_path: None,
                duration_ms: 0.0,
                width: 1920,
                height: 1080,
                file_size_bytes: meta.len(),
                folder: None,
                created_at: created,
                modified_at: modified,
            });
        }

        library
            .entries
            .sort_by(|a, b| b.modified_at.cmp(&a.modified_at));
        library
    }
}
