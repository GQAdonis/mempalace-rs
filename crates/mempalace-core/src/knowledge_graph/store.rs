//! Abstract temporal knowledge graph API (SQLite or SurrealDB implementations).

use async_trait::async_trait;

use super::types::{Fact, KgStats};

/// Temporal entity–relationship graph: entities and triples with validity intervals.
#[async_trait]
pub trait KnowledgeGraphStore: Send + Sync {
    /// Insert a triple. Idempotent for open `(subject, predicate, object)`.
    #[allow(clippy::too_many_arguments)]
    async fn add_triple(
        &self,
        subject: &str,
        predicate: &str,
        object: &str,
        valid_from: Option<&str>,
        valid_to: Option<&str>,
        confidence: f64,
        source_closet: Option<&str>,
        source_file: Option<&str>,
    ) -> anyhow::Result<()>;

    /// Close all open triples matching `(subject, predicate, object)`.
    async fn invalidate(
        &self,
        subject: &str,
        predicate: &str,
        object: &str,
        ended: Option<&str>,
    ) -> anyhow::Result<()>;

    /// Query facts for an entity; `direction`: outgoing | incoming | both.
    async fn query_entity(
        &self,
        name: &str,
        as_of: Option<&str>,
        direction: &str,
    ) -> anyhow::Result<Vec<Fact>>;

    /// Timeline of facts for one entity, or all facts if `entity` is None.
    async fn timeline(&self, entity: Option<&str>) -> anyhow::Result<Vec<Fact>>;

    async fn stats(&self) -> anyhow::Result<KgStats>;
}
