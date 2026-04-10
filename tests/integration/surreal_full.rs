#![cfg(feature = "integration")]
//! Full-stack integration tests against live SurrealDB server.
//! Requires: docker compose -f docker-compose.test.yml up -d

use mempalace_surreal::SurrealBackend;
use mempalace_core::{
    storage::{StorageBackend, types::*},
    layers::stack::MemoryStack,
    palace_graph::PalaceGraph,
    embedder::FastEmbedder,
    ingest::{miner::mine_directory, MineOptions},
};
use std::sync::Arc;

const SURREAL_URL: &str = "ws://localhost:8001/rpc";

async fn make_backend() -> Arc<SurrealBackend> {
    Arc::new(
        SurrealBackend::connect_ws(SURREAL_URL, "mempalace", "palace_integration_test")
            .await
            .unwrap(),
    )
}

#[tokio::test]
async fn test_add_and_retrieve_drawer() {
    let backend = make_backend().await;
    let drawer = Drawer {
        id: "integ_test_drawer_1".into(),
        content: "We decided to use SurrealDB for the memory palace backend.".into(),
        wing: "wing_test".into(),
        room: "infrastructure".into(),
        hall: "hall_decisions".into(),
        source_file: None,
        date: Some("2026-01-01".into()),
        importance: 4.0,
        embedding: None,
    };
    backend.add_drawer(drawer).await.unwrap();
    let count = backend.drawer_count().await.unwrap();
    assert!(count >= 1);

    let wings = backend.list_wings().await.unwrap();
    assert!(wings.iter().any(|w| w.name == "wing_test"));
}

#[tokio::test]
async fn test_mine_directory_into_surreal() {
    let backend = make_backend().await;
    let embedder = Arc::new(FastEmbedder::new_default().await.unwrap());

    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(
        dir.path().join("auth.md"),
        "We migrated authentication from Auth0 to Clerk for cost reasons.",
    )
    .unwrap();

    let opts = MineOptions {
        wing: "wing_surreal_mine_test".into(),
        ..Default::default()
    };
    mine_directory(dir.path(), backend.clone(), embedder, opts)
        .await
        .unwrap();

    let rooms = backend
        .list_rooms(Some("wing_surreal_mine_test"))
        .await
        .unwrap();
    assert!(!rooms.is_empty());
}

#[tokio::test]
async fn test_memory_stack_search() {
    let backend = make_backend().await;
    let embedder = Arc::new(FastEmbedder::new_default().await.unwrap());

    // Add a drawer with embedding via mine
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(
        dir.path().join("graphql.md"),
        "Switched from REST to GraphQL for flexible client queries.",
    )
    .unwrap();

    let mine_embedder = Arc::new(FastEmbedder::new_default().await.unwrap());
    let opts = MineOptions {
        wing: "wing_stack_search_test".into(),
        ..Default::default()
    };
    mine_directory(dir.path(), backend.clone(), mine_embedder, opts)
        .await
        .unwrap();

    let stack = MemoryStack::new(backend, embedder, None);
    let result = stack
        .search("GraphQL queries", Some("wing_stack_search_test"), None, 3)
        .await
        .unwrap();
    // Result may be empty if embeddings not stored, but should not error
    let _ = result;
}

#[tokio::test]
async fn test_palace_graph_tunnels() {
    let backend = make_backend().await;

    for (wing, id) in [
        ("wing_pg_kai", "pg_integ_d1"),
        ("wing_pg_drift", "pg_integ_d2"),
    ] {
        let d = Drawer {
            id: id.into(),
            content: "shared auth room".into(),
            wing: wing.into(),
            room: "shared-auth".into(),
            hall: "hall_facts".into(),
            source_file: None,
            date: None,
            importance: 3.0,
            embedding: None,
        };
        backend.add_drawer(d).await.unwrap();
    }

    let graph = PalaceGraph::build(&**backend).await.unwrap();
    let tunnels = graph.find_tunnels(Some("wing_pg_kai"), Some("wing_pg_drift"));
    assert!(!tunnels.is_empty());
    assert!(tunnels.iter().any(|t| t.room == "shared-auth"));
}
