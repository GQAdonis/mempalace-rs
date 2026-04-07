// Unit tests for SurrealDB backend — uses in-memory SurrealDB, no Docker needed.
use mempalace_core::storage::{StorageBackend, types::*};
use mempalace_surreal::SurrealBackend;

async fn make_backend() -> SurrealBackend {
    SurrealBackend::connect_memory("mempalace", "palace")
        .await
        .unwrap()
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
