#![cfg(feature = "kg-sqlite")]

use mempalace_core::knowledge_graph::{KnowledgeGraphStore, SqliteKnowledgeGraph};

fn make_kg() -> SqliteKnowledgeGraph {
    SqliteKnowledgeGraph::new_in_memory().unwrap()
}

#[tokio::test]
async fn test_add_triple_and_query_entity() {
    let kg = make_kg();
    kg.add_triple(
        "Kai",
        "works_on",
        "Orion",
        Some("2025-06-01"),
        None,
        1.0,
        None,
        None,
    )
    .await
    .unwrap();

    let facts = kg.query_entity("Kai", None, "outgoing").await.unwrap();
    assert_eq!(facts.len(), 1);
    assert_eq!(facts[0].predicate, "works_on");
    assert_eq!(facts[0].object, "Orion");
    assert!(facts[0].current);
}

#[tokio::test]
async fn test_invalidate_removes_from_current_facts() {
    let kg = make_kg();
    kg.add_triple(
        "Maya",
        "assigned_to",
        "auth-migration",
        Some("2026-01-15"),
        None,
        1.0,
        None,
        None,
    )
    .await
    .unwrap();
    kg.invalidate(
        "Maya",
        "assigned_to",
        "auth-migration",
        Some("2026-02-01"),
    )
    .await
    .unwrap();

    let current = kg.query_entity("Maya", None, "outgoing").await.unwrap();
    assert!(current.iter().all(|f| !f.current));
}

#[tokio::test]
async fn test_temporal_query_as_of_date() {
    let kg = make_kg();
    kg.add_triple(
        "Kai",
        "works_on",
        "Orion",
        Some("2025-06-01"),
        Some("2026-03-01"),
        1.0,
        None,
        None,
    )
    .await
    .unwrap();

    let jan = kg.query_entity("Kai", Some("2026-01-20"), "outgoing")
        .await
        .unwrap();
    assert!(!jan.is_empty());

    let may = kg.query_entity("Kai", Some("2026-05-01"), "outgoing")
        .await
        .unwrap();
    assert!(may.is_empty() || may.iter().all(|f| !f.current));
}

#[tokio::test]
async fn test_timeline_is_chronological() {
    let kg = make_kg();
    kg.add_triple(
        "Alice",
        "started",
        "project-a",
        Some("2025-01-01"),
        None,
        1.0,
        None,
        None,
    )
    .await
    .unwrap();
    kg.add_triple(
        "Alice",
        "completed",
        "project-a",
        Some("2025-06-01"),
        None,
        1.0,
        None,
        None,
    )
    .await
    .unwrap();

    let timeline = kg.timeline(Some("Alice")).await.unwrap();
    assert_eq!(timeline.len(), 2);
    assert_eq!(timeline[0].predicate, "started");
    assert_eq!(timeline[1].predicate, "completed");
}

#[tokio::test]
async fn test_stats_reflect_entity_and_triple_counts() {
    let kg = make_kg();
    kg.add_triple("Bob", "knows", "Alice", None, None, 1.0, None, None)
        .await
        .unwrap();
    let stats = kg.stats().await.unwrap();
    assert!(stats.entities >= 2);
    assert!(stats.triples >= 1);
}
