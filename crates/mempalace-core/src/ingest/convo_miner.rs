//! Conversation file miner — normalizes, chunks by exchange pair, embeds and stores.

use crate::embedder::Embedder;
use crate::normalize::{chunker::chunk_exchanges, formats::normalize_content};
use crate::storage::{types::Drawer, StorageBackend};
use std::path::Path;
use std::sync::Arc;
use walkdir::WalkDir;

use super::MineOptions;

const CONVO_EXTS: &[&str] = &["txt", "json", "jsonl", "md"];

/// Mine a directory of conversation exports: normalize → chunk by exchange → embed → store.
pub async fn mine_conversations(
    dir: &Path,
    backend: Arc<dyn StorageBackend>,
    embedder: Arc<dyn Embedder>,
    opts: MineOptions,
) -> anyhow::Result<()> {
    let wing = if opts.wing.is_empty() {
        "conversations".to_string()
    } else {
        opts.wing.clone()
    };

    for entry in WalkDir::new(dir)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !CONVO_EXTS.contains(&ext.as_str()) {
            continue;
        }

        let raw = match std::fs::read_to_string(path) {
            Ok(c) => c,
            Err(_) => continue,
        };

        // Normalize to standard transcript format
        let hint = Some(ext.as_str());
        let normalized = normalize_content(&raw, hint);
        if normalized.trim().is_empty() {
            continue;
        }

        let chunks = chunk_exchanges(&normalized);
        let path_str = path.to_string_lossy();
        let room = opts.room_detector.detect(&path_str);

        for chunk in chunks {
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
                hall: "hall_facts".to_string(),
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

fn compute_hash(content: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(content.as_bytes()))
}
