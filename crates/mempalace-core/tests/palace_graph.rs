use mempalace_core::palace_graph::PalaceGraph;
use mempalace_core::storage::StorageBackend;
use mempalace_core::storage::types::*;
use mempalace_surreal::SurrealBackend;
use std::sync::Arc;

async fn populated_backend() -> Arc<SurrealBackend> {
    let store = SurrealBackend::connect_memory("mempalace", "palace").await.unwrap();
    // auth-migration room appears in three wings → tunnel
    for (wing, id) in [("wing_kai", "d1"), ("wing_driftwood", "d2"), ("wing_priya", "d3")] {
        let d = Drawer {
            id: id.into(),
            content: format!("auth content for {wing}"),
            wing: wing.into(),
            room: "auth-migration".into(),
            hall: "hall_facts".into(),
            source_file: None,
            date: None,
            importance: 3.0,
            embedding: None,
        };
        store.add_drawer(d).await.unwrap();
    }
    Arc::new(store)
}

#[tokio::test]
async fn test_tunnel_found_for_shared_room() {
    let backend = populated_backend().await;
    let graph = PalaceGraph::build(&*backend).await.unwrap();
    let tunnels = graph.find_tunnels(None, None);
    assert!(!tunnels.is_empty());
    let auth_tunnel = tunnels.iter().find(|t| t.room == "auth-migration");
    assert!(auth_tunnel.is_some());
    let t = auth_tunnel.unwrap();
    assert!(t.wings.len() >= 2);
}

#[tokio::test]
async fn test_traverse_bfs_finds_connected_rooms() {
    let backend = populated_backend().await;
    let graph = PalaceGraph::build(&*backend).await.unwrap();
    let results = graph.traverse("auth-migration", 2);
    assert!(!results.is_empty());
    // The start room must appear at hop=0 (may not be results[0] if multiple wings contain it)
    assert!(results.iter().any(|n| n.room == "auth-migration" && n.hop == 0));
}

#[tokio::test]
async fn test_graph_stats_counts_tunnel_rooms() {
    let backend = populated_backend().await;
    let graph = PalaceGraph::build(&*backend).await.unwrap();
    let stats = graph.stats();
    assert!(stats.tunnel_rooms >= 1);
}

#[tokio::test]
async fn test_find_tunnels_between_specific_wings() {
    let backend = populated_backend().await;
    let graph = PalaceGraph::build(&*backend).await.unwrap();
    let tunnels = graph.find_tunnels(Some("wing_kai"), Some("wing_driftwood"));
    assert!(!tunnels.is_empty());
    assert!(tunnels.iter().all(|t|
        t.wings.contains(&"wing_kai".to_string()) && t.wings.contains(&"wing_driftwood".to_string())
    ));
}
