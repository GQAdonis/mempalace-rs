//! StorageBackend trait — the interface for all storage drivers.

pub mod types;

use async_trait::async_trait;
use types::{Drawer, DrawerFilter, DrawerHit, RoomStats, WingStats};

#[async_trait]
pub trait StorageBackend: Send + Sync {
    // ── Drawers (write) ──────────────────────────────────────────────────
    async fn add_drawer(&self, drawer: Drawer) -> anyhow::Result<String>;
    async fn delete_drawer(&self, id: &str) -> anyhow::Result<()>;

    // ── Drawers (read) ───────────────────────────────────────────────────
    async fn get_drawer(&self, id: &str) -> anyhow::Result<Option<Drawer>>;
    async fn list_drawers(&self, filter: DrawerFilter, limit: usize)
    -> anyhow::Result<Vec<Drawer>>;
    async fn search_drawers(
        &self,
        query_embedding: &[f32],
        filter: DrawerFilter,
        n: usize,
    ) -> anyhow::Result<Vec<DrawerHit>>;
    async fn check_duplicate(&self, content_hash: &str) -> anyhow::Result<bool>;

    // ── Taxonomy ─────────────────────────────────────────────────────────
    async fn list_wings(&self) -> anyhow::Result<Vec<WingStats>>;
    async fn list_rooms(&self, wing: Option<&str>) -> anyhow::Result<Vec<RoomStats>>;
    async fn drawer_count(&self) -> anyhow::Result<usize>;
}
