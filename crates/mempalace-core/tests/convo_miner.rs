use mempalace_core::ingest::convo_miner::mine_conversations;
use mempalace_surreal::SurrealBackend;
use mempalace_core::storage::StorageBackend;
use std::sync::Arc;
use tempfile::TempDir;

#[tokio::test]
async fn test_convo_mine_chunks_by_exchange_pair() {
    let dir = TempDir::new().unwrap();
    // 3 exchange pairs — each should become a drawer
    let transcript = "> What is Rust?\nRust is a systems language.\n> Why?\nMemory safety.\n> More?\nYes more detail.";
    std::fs::write(dir.path().join("chat.txt"), transcript).unwrap();

    let backend = Arc::new(SurrealBackend::connect_memory("mp", "p").await.unwrap());
    let embedder = Arc::new(mempalace_core::embedder::FastEmbedder::new_default().await.unwrap());
    mine_conversations(dir.path(), backend.clone(), embedder, Default::default()).await.unwrap();

    assert_eq!(backend.drawer_count().await.unwrap(), 3);
}
