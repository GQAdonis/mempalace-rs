use mempalace_core::ingest::miner::mine_directory;
use mempalace_core::ingest::MineOptions;
use mempalace_surreal::SurrealBackend;
use mempalace_core::storage::StorageBackend;
use std::sync::Arc;
use tempfile::TempDir;

#[tokio::test]
async fn test_mine_produces_drawers_for_text_files() {
    let dir = TempDir::new().unwrap();
    std::fs::write(
        dir.path().join("notes.md"),
        "We decided to use GraphQL because REST was too verbose.\n\nThis is a second paragraph for chunking.",
    ).unwrap();

    let backend = Arc::new(SurrealBackend::connect_memory("mp", "p").await.unwrap());
    let embedder = Arc::new(mempalace_core::embedder::FastEmbedder::new_default().await.unwrap());
    let opts = MineOptions { wing: "wing_test".into(), ..Default::default() };
    mine_directory(dir.path(), backend.clone(), embedder, opts).await.unwrap();
    assert!(backend.drawer_count().await.unwrap() > 0);
}

#[tokio::test]
async fn test_mine_skips_git_and_target_dirs() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    std::fs::write(dir.path().join(".git/config"), "git config content").unwrap();
    std::fs::write(dir.path().join("real.md"), "Real content here that should be mined.").unwrap();

    let backend = Arc::new(SurrealBackend::connect_memory("mp", "p").await.unwrap());
    let embedder = Arc::new(mempalace_core::embedder::FastEmbedder::new_default().await.unwrap());
    mine_directory(dir.path(), backend.clone(), embedder, Default::default()).await.unwrap();

    let drawers = backend.list_drawers(Default::default(), 100).await.unwrap();
    assert!(drawers.iter().all(|d| {
        !d.source_file.as_deref().unwrap_or("").contains(".git")
    }));
}
