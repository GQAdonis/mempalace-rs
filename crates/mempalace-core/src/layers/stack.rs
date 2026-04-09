// crates/mempalace-core/src/layers/stack.rs
use super::{layer0, layer1, layer2, layer3};
use crate::embedder::Embedder;
use crate::storage::StorageBackend;
use std::sync::Arc;

/// Current palace status.
#[derive(Debug, Clone)]
pub struct StackStatus {
    pub total_drawers: usize,
    pub total_wings: usize,
    pub total_rooms: usize,
    pub identity_loaded: bool,
}

/// The 4-layer memory stack.
pub struct MemoryStack {
    pub(super) backend: Arc<dyn StorageBackend>,
    pub(super) embedder: Arc<dyn Embedder>,
    /// Optional path override for the identity file (used in tests).
    identity_path: Option<std::path::PathBuf>,
}

impl MemoryStack {
    pub fn new(
        backend: Arc<dyn StorageBackend>,
        embedder: Arc<dyn Embedder>,
        identity_path: Option<std::path::PathBuf>,
    ) -> Self {
        Self {
            backend,
            embedder,
            identity_path,
        }
    }

    /// Wake-up context: L0 (identity) + L1 (essential story).
    pub async fn wake_up(&self, wing: Option<&str>) -> anyhow::Result<String> {
        let (l0, _) = layer0::load_identity(self.identity_path.as_deref()).await;
        let l1 = layer1::build_essential_story(&*self.backend).await?;
        let _ = wing; // reserved for future wing-scoped wake-up
        Ok(format!("{l0}\n{l1}"))
    }

    /// On-demand recall: L2 filtered by wing/room.
    pub async fn recall(
        &self,
        wing: Option<&str>,
        room: Option<&str>,
        limit: usize,
    ) -> anyhow::Result<String> {
        layer2::build_on_demand(&*self.backend, wing, room, limit).await
    }

    /// Deep search: L3 semantic similarity.
    pub async fn search(
        &self,
        query: &str,
        wing: Option<&str>,
        room: Option<&str>,
        n: usize,
    ) -> anyhow::Result<String> {
        layer3::build_search_results(&*self.backend, &*self.embedder, query, wing, room, n).await
    }

    /// Palace status summary.
    pub async fn status(&self) -> anyhow::Result<StackStatus> {
        let total_drawers = self.backend.drawer_count().await?;
        let wings = self.backend.list_wings().await?;
        let rooms = self.backend.list_rooms(None).await?;
        let (_, identity_loaded) = layer0::load_identity(self.identity_path.as_deref()).await;
        Ok(StackStatus {
            total_drawers,
            total_wings: wings.len(),
            total_rooms: rooms.len(),
            identity_loaded,
        })
    }
}
