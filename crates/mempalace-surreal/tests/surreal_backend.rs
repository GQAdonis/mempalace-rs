// Unit tests for SurrealDB backend — uses in-memory SurrealDB, no Docker needed.
use mempalace_core::storage::{StorageBackend, types::*};
use mempalace_surreal::SurrealBackend;

async fn make_backend() -> SurrealBackend {
    SurrealBackend::connect_memory("mempalace", "palace")
        .await
        .unwrap()
}

fn make_drawer(wing: &str, room: &str) -> Drawer {
    Drawer {
        id: uuid::Uuid::new_v4().to_string(),
        content: "test content".into(),
        wing: wing.into(),
        room: room.into(),
        hall: "hall_facts".into(),
        source_file: None,
        date: None,
        importance: 1.0,
        embedding: None,
    }
}

#[tokio::test]
async fn test_add_and_count_drawer() {
    let store = make_backend().await;
    let drawer = Drawer {
        id: "d1".into(),
        content: "auth migration to Clerk".into(),
        wing: "wing_myapp".into(),
        room: "auth-migration".into(),
        hall: "hall_facts".into(),
        source_file: None,
        date: None,
        importance: 3.0,
        embedding: None,
    };
    store.add_drawer(drawer).await.unwrap();
    assert_eq!(store.drawer_count().await.unwrap(), 1);
}

#[tokio::test]
async fn test_list_wings_reflects_added_drawers() {
    let store = make_backend().await;
    for i in 0..3 {
        let d = Drawer {
            id: format!("d{i}"),
            content: "test content".into(),
            wing: "wing_myapp".into(),
            room: "general".into(),
            hall: "hall_facts".into(),
            source_file: None,
            date: None,
            importance: 1.0,
            embedding: None,
        };
        store.add_drawer(d).await.unwrap();
    }
    let wings = store.list_wings().await.unwrap();
    assert_eq!(wings.len(), 1);
    assert_eq!(wings[0].name, "wing_myapp");
    assert_eq!(wings[0].count, 3);
}

#[tokio::test]
async fn test_delete_drawer_removes_it() {
    let store = make_backend().await;
    let d = Drawer {
        id: "del1".into(),
        content: "x".into(),
        wing: "w".into(),
        room: "r".into(),
        hall: "h".into(),
        source_file: None,
        date: None,
        importance: 1.0,
        embedding: None,
    };
    store.add_drawer(d).await.unwrap();
    store.delete_drawer("del1").await.unwrap();
    assert_eq!(store.drawer_count().await.unwrap(), 0);
}

#[tokio::test]
async fn test_get_drawer_returns_stored_content() {
    let store = make_backend().await;
    let d = Drawer {
        id: "get1".into(),
        content: "find me".into(),
        wing: "wing_a".into(),
        room: "room_a".into(),
        hall: "hall_facts".into(),
        source_file: None,
        date: None,
        importance: 2.0,
        embedding: None,
    };
    store.add_drawer(d).await.unwrap();
    let retrieved = store.get_drawer("get1").await.unwrap();
    assert!(retrieved.is_some());
    assert_eq!(retrieved.unwrap().content, "find me");
}

#[tokio::test]
async fn test_list_drawers_with_wing_filter() {
    let store = make_backend().await;
    for i in 0..2 {
        store
            .add_drawer(Drawer {
                id: format!("a{i}"),
                content: "content".into(),
                wing: "wing_a".into(),
                room: "r".into(),
                hall: "hall_facts".into(),
                source_file: None,
                date: None,
                importance: 1.0,
                embedding: None,
            })
            .await
            .unwrap();
    }
    store
        .add_drawer(Drawer {
            id: "b0".into(),
            content: "other".into(),
            wing: "wing_b".into(),
            room: "r".into(),
            hall: "hall_facts".into(),
            source_file: None,
            date: None,
            importance: 1.0,
            embedding: None,
        })
        .await
        .unwrap();

    let filter = DrawerFilter {
        wing: Some("wing_a".into()),
        ..Default::default()
    };
    let drawers = store.list_drawers(filter, 10).await.unwrap();
    assert_eq!(drawers.len(), 2);
    assert!(drawers.iter().all(|d| d.wing == "wing_a"));
}

#[tokio::test]
async fn test_check_duplicate() {
    let backend = SurrealBackend::connect_memory("mempalace", "palace").await.unwrap();
    let drawer = make_drawer("wing1", "room1");
    let content = drawer.content.clone();
    backend.add_drawer(drawer).await.unwrap();
    // Compute the same hash the backend would use
    use sha2::Digest;
    let hash = hex::encode(sha2::Sha256::digest(content.as_bytes()));
    assert!(backend.check_duplicate(&hash).await.unwrap(), "Should detect duplicate by hash");
    assert!(!backend.check_duplicate("nonexistent_hash").await.unwrap());
}

#[tokio::test]
async fn test_list_rooms() {
    let backend = SurrealBackend::connect_memory("mempalace", "palace").await.unwrap();
    let d = make_drawer("wingA", "roomX");
    backend.add_drawer(d).await.unwrap();
    let mut d2 = make_drawer("wingA", "roomY");
    d2.id = uuid::Uuid::new_v4().to_string();
    backend.add_drawer(d2).await.unwrap();
    let rooms = backend.list_rooms(Some("wingA")).await.unwrap();
    assert_eq!(rooms.len(), 2);
    let names: Vec<&str> = rooms.iter().map(|r| r.name.as_str()).collect();
    assert!(names.contains(&"roomX"));
    assert!(names.contains(&"roomY"));
}

#[tokio::test]
async fn test_search_drawers_ordering() {
    let backend = SurrealBackend::connect_memory("mempalace", "palace").await.unwrap();
    // Drawer A: embedding all 1s
    let mut a = make_drawer("wing1", "room1");
    a.embedding = Some(vec![1.0_f32; 384]);
    backend.add_drawer(a).await.unwrap();
    // Drawer B: embedding all -1s (opposite direction)
    let mut b = make_drawer("wing1", "room1");
    b.id = uuid::Uuid::new_v4().to_string();
    b.content = "opposite content".to_string();
    b.embedding = Some(vec![-1.0_f32; 384]);
    backend.add_drawer(b).await.unwrap();
    // Query with all 1s — A should score higher than B
    let query_vec = vec![1.0_f32; 384];
    let hits = backend.search_drawers(&query_vec, DrawerFilter::default(), 2).await.unwrap();
    assert_eq!(hits.len(), 2);
    assert!(hits[0].similarity >= hits[1].similarity, "Results should be ordered by descending similarity");
    assert_eq!(hits[0].drawer.content, "test content");
}
