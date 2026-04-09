#![cfg(feature = "integration")]

use mempalace_core::storage::{types::*, StorageBackend};
use mempalace_pg::PgBackend;

const PG_URL: &str = "postgres://mempalace:mempalace@localhost:5433/mempalace_test";

#[tokio::test]
async fn test_pg_add_and_vector_search() {
    let store = PgBackend::connect(PG_URL).await
        .expect("Postgres must be running on :5433 (docker compose -f docker-compose.test.yml up -d)");

    let embedding: Vec<f32> = (0..384).map(|i| (i as f32) / 384.0).collect();
    let drawer = Drawer {
        id: uuid::Uuid::new_v4().to_string(),
        content: "decided to use pgvector for embeddings".into(),
        wing: "wing_pg_test".into(),
        room: "database".into(),
        hall: "hall_facts".into(),
        source_file: None,
        date: None,
        importance: 3.0,
        embedding: Some(embedding.clone()),
    };
    store.add_drawer(drawer).await.unwrap();

    let hits = store.search_drawers(&embedding, Default::default(), 1).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].similarity > 0.99);
}
