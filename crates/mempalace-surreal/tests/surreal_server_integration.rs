#![cfg(feature = "integration")]

use mempalace_core::storage::{types::*, StorageBackend};
use mempalace_surreal::SurrealBackend;

const SURREAL_URL: &str = "ws://localhost:8001/rpc";

#[tokio::test]
async fn test_server_mode_add_and_search() {
    let store = SurrealBackend::connect_ws(SURREAL_URL, "mempalace", "palace")
        .await
        .expect("SurrealDB server must be running on :8001 (docker compose -f docker-compose.test.yml up -d)");

    let embedding = vec![0.1f32; 384];
    let drawer = Drawer {
        id: uuid::Uuid::new_v4().to_string(),
        content: "auth migration to Clerk — decided because of pricing".into(),
        wing: "wing_test".into(),
        room: "auth-migration".into(),
        hall: "hall_facts".into(),
        source_file: None,
        date: None,
        importance: 4.0,
        embedding: Some(embedding.clone()),
    };
    store.add_drawer(drawer).await.unwrap();

    let hits = store
        .search_drawers(&embedding, Default::default(), 1)
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].similarity > 0.9);
}
