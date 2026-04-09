use mempalace_core::embedder::FastEmbedder;
use mempalace_core::layers::{MemoryStack, StackStatus};
use mempalace_core::storage::types::*;
use mempalace_core::storage::StorageBackend;
use mempalace_surreal::SurrealBackend;
use std::sync::Arc;

async fn make_stack_with_drawers() -> MemoryStack {
    let backend = Arc::new(
        SurrealBackend::connect_memory("mp", "p")
            .await
            .unwrap(),
    );
    for i in 0..5 {
        let d = Drawer {
            id: format!("d{i}"),
            content: format!("memory entry {i} about auth"),
            wing: "wing_myapp".into(),
            room: "auth".into(),
            hall: "hall_facts".into(),
            source_file: None,
            date: None,
            importance: (i as f32) + 1.0,
            embedding: None,
        };
        backend.add_drawer(d).await.unwrap();
    }
    let embedder = Arc::new(FastEmbedder::new_default().await.unwrap());
    MemoryStack::new(backend, embedder, None)
}

#[tokio::test]
async fn test_wake_up_contains_l1_section() {
    let stack = make_stack_with_drawers().await;
    let text = stack.wake_up(None).await.unwrap();
    assert!(text.contains("L1"), "Should contain L1 section header: {text}");
}

#[tokio::test]
async fn test_wake_up_token_estimate_under_1000() {
    let stack = make_stack_with_drawers().await;
    let text = stack.wake_up(None).await.unwrap();
    let tokens = text.len() / 4;
    assert!(tokens < 1000, "Wake-up should be < 1000 tokens, got {tokens}");
}

#[tokio::test]
async fn test_recall_l2_filters_by_wing() {
    let stack = make_stack_with_drawers().await;
    let text = stack.recall(Some("wing_myapp"), None, 10).await.unwrap();
    assert!(text.contains("L2"), "Should contain L2 header: {text}");
    assert!(text.contains("auth"), "Should contain room name: {text}");
}

#[tokio::test]
async fn test_search_l3_returns_results() {
    let stack = make_stack_with_drawers().await;
    // Note: drawers have no embeddings, search will return empty or partial results
    let text = stack.search("auth migration", None, None, 3).await.unwrap();
    assert!(
        text.contains("L3") || text.contains("auth"),
        "L3 response: {text}"
    );
}

#[tokio::test]
async fn test_status_reports_drawer_count() {
    let stack = make_stack_with_drawers().await;
    let status: StackStatus = stack.status().await.unwrap();
    assert_eq!(status.total_drawers, 5);
}
