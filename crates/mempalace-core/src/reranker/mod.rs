//! Reranker trait and implementations.
//! A reranker takes a query + candidate DrawerHits and returns them reordered.

pub(crate) mod passthrough;
pub(crate) mod rrf;

pub use passthrough::PassthroughReranker;
pub use rrf::ReciprocRankFusion;

use crate::storage::types::DrawerHit;

/// Synchronous reranker trait. Object-safe.
pub trait Reranker: Send + Sync {
    fn rerank(&self, query: &str, candidates: Vec<DrawerHit>) -> Vec<DrawerHit>;
}
