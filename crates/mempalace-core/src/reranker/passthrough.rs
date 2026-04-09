use crate::reranker::Reranker;
use crate::storage::types::DrawerHit;

/// Passthrough reranker — returns candidates unchanged.
pub struct PassthroughReranker;

impl Reranker for PassthroughReranker {
    fn rerank(&self, _query: &str, candidates: Vec<DrawerHit>) -> Vec<DrawerHit> {
        candidates
    }
}
