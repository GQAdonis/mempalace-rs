//! Project file miner — walks a directory tree, chunks files, embeds and stores them.

use crate::embedder::Embedder;
use crate::normalize::chunker::chunk_by_paragraph;
use crate::storage::{types::Drawer, StorageBackend};
use std::path::Path;
use std::sync::Arc;
use walkdir::WalkDir;

use super::MineOptions;

/// Directories to skip during file mining.
const SKIP_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "__pycache__",
    ".venv",
    "venv",
    "dist",
    "build",
    ".next",
    ".mempalace",
    "target",
];

/// File extensions to accept.
const ACCEPT_EXTS: &[&str] = &[
    "md", "txt", "rs", "py", "js", "ts", "tsx", "jsx", "go", "java", "c", "cpp", "h", "yaml",
    "yml", "toml", "json", "html", "css", "sh", "sql",
];

/// Mine a directory tree: walk files, chunk, embed, store.
/// Skips binary files and ignored directories.
pub async fn mine_directory(
    dir: &Path,
    backend: Arc<dyn StorageBackend>,
    embedder: Arc<dyn Embedder>,
    opts: MineOptions,
) -> anyhow::Result<()> {
    let wing = if opts.wing.is_empty() {
        "general".to_string()
    } else {
        opts.wing.clone()
    };

    for entry in WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| !is_skip_dir(e))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let path = entry.path();
        // Accept only known text extensions
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !ACCEPT_EXTS.contains(&ext.as_str()) {
            continue;
        }

        let content = match std::fs::read_to_string(path) {
            Ok(c) => c,
            Err(_) => continue, // skip binary or unreadable
        };

        if content.trim().is_empty() {
            continue;
        }

        let path_str = path.to_string_lossy();
        let room = opts.room_detector.detect(&path_str);
        let hall = "hall_facts".to_string();

        let chunks = chunk_by_paragraph(&content);
        for chunk in chunks {
            // Check for duplicates before embedding
            let hash = compute_hash(&chunk);
            if backend.check_duplicate(&hash).await? {
                continue;
            }

            let embedding = embedder.embed(&chunk).await?;
            let drawer = Drawer {
                id: uuid::Uuid::new_v4().to_string(),
                content: chunk,
                wing: wing.clone(),
                room: room.clone(),
                hall: hall.clone(),
                source_file: Some(path_str.to_string()),
                date: None,
                importance: 1.0,
                embedding: Some(embedding),
            };
            backend.add_drawer(drawer).await?;
        }
    }
    Ok(())
}

fn is_skip_dir(entry: &walkdir::DirEntry) -> bool {
    if !entry.file_type().is_dir() {
        return false;
    }
    entry
        .file_name()
        .to_str()
        .map(|name| SKIP_DIRS.contains(&name))
        .unwrap_or(false)
}

fn compute_hash(content: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(content.as_bytes()))
}
