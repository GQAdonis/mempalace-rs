use async_trait::async_trait;
use mempalace_core::storage::StorageBackend;
use mempalace_core::storage::types::{Drawer, DrawerFilter, DrawerHit, RoomStats, WingStats};

struct MockStorage;

#[async_trait]
impl StorageBackend for MockStorage {
    async fn add_drawer(&self, drawer: Drawer) -> anyhow::Result<String> {
        Ok(drawer.id.clone())
    }
    async fn delete_drawer(&self, _id: &str) -> anyhow::Result<()> {
        Ok(())
    }
    async fn get_drawer(&self, _id: &str) -> anyhow::Result<Option<Drawer>> {
        Ok(None)
    }
    async fn list_drawers(&self, _f: DrawerFilter, _l: usize) -> anyhow::Result<Vec<Drawer>> {
        Ok(vec![])
    }
    async fn search_drawers(
        &self,
        _emb: &[f32],
        _f: DrawerFilter,
        _n: usize,
    ) -> anyhow::Result<Vec<DrawerHit>> {
        Ok(vec![])
    }
    async fn check_duplicate(&self, _h: &str) -> anyhow::Result<bool> {
        Ok(false)
    }
    async fn list_wings(&self) -> anyhow::Result<Vec<WingStats>> {
        Ok(vec![])
    }
    async fn list_rooms(&self, _w: Option<&str>) -> anyhow::Result<Vec<RoomStats>> {
        Ok(vec![])
    }
    async fn drawer_count(&self) -> anyhow::Result<usize> {
        Ok(0)
    }
}

#[tokio::test]
async fn test_mock_backend_satisfies_trait() {
    let store: Box<dyn StorageBackend> = Box::new(MockStorage);
    assert_eq!(store.drawer_count().await.unwrap(), 0);
    assert!(!store.check_duplicate("abc").await.unwrap());
}

#[tokio::test]
async fn test_add_drawer_returns_id() {
    let store = MockStorage;
    let drawer = Drawer {
        id: "test-id".to_string(),
        content: "test content".to_string(),
        wing: "wing_general".to_string(),
        room: "general".to_string(),
        hall: "hall_facts".to_string(),
        source_file: None,
        date: None,
        importance: 3.0,
        embedding: None,
    };
    let id = store.add_drawer(drawer).await.unwrap();
    assert_eq!(id, "test-id");
}
