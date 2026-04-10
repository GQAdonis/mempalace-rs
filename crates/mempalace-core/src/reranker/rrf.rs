use crate::reranker::Reranker;
use crate::storage::types::DrawerHit;
use std::collections::HashMap;

/// Reciprocal Rank Fusion.
/// score(doc) = Σ 1 / (k + rank_in_list_i) across all input lists.
pub struct ReciprocRankFusion {
    k: usize,
}

impl ReciprocRankFusion {
    pub fn new(k: usize) -> Self {
        Self { k }
    }

    /// Merge multiple ranked lists using RRF scoring.
    /// Returns a single merged list sorted by descending RRF score.
    ///
    /// Note: the `DrawerHit.similarity` field in the returned results is set to the
    /// computed RRF score, NOT the original embedding similarity from the input lists.
    pub fn merge(&self, lists: Vec<Vec<DrawerHit>>) -> Vec<DrawerHit> {
        // Accumulate RRF scores keyed by drawer id
        let mut scores: HashMap<String, f32> = HashMap::new();
        // Keep a representative DrawerHit for each id (first seen)
        let mut by_id: HashMap<String, DrawerHit> = HashMap::new();

        for list in lists {
            for (rank, hit) in list.into_iter().enumerate() {
                let score = 1.0 / (self.k as f32 + rank as f32 + 1.0);
                let id = hit.drawer.id.clone();
                *scores.entry(id.clone()).or_insert(0.0) += score;
                by_id.entry(id).or_insert(hit);
            }
        }

        let mut merged: Vec<DrawerHit> = by_id
            .into_values()
            .map(|mut hit| {
                // Replace similarity with RRF score
                hit.similarity = *scores.get(&hit.drawer.id).unwrap_or(&0.0);
                hit
            })
            .collect();

        // Sort by descending RRF score, then by id for determinism
        merged.sort_by(|a, b| {
            b.similarity
                .partial_cmp(&a.similarity)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.drawer.id.cmp(&b.drawer.id))
        });
        merged
    }
}

/// RRF can also act as a `Reranker` for a single list (just re-scores by rank).
impl Reranker for ReciprocRankFusion {
    fn rerank(&self, _query: &str, candidates: Vec<DrawerHit>) -> Vec<DrawerHit> {
        self.merge(vec![candidates])
    }
}
