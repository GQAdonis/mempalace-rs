use mempalace_core::reranker::{PassthroughReranker, ReciprocRankFusion, Reranker};
use mempalace_core::storage::types::*;

fn make_hits(scores: &[f32]) -> Vec<DrawerHit> {
    scores
        .iter()
        .enumerate()
        .map(|(i, &s)| DrawerHit {
            drawer: Drawer {
                id: i.to_string(),
                content: format!("hit {i}"),
                wing: "w".into(),
                room: "r".into(),
                hall: "h".into(),
                source_file: None,
                date: None,
                importance: 1.0,
                embedding: None,
            },
            similarity: s,
        })
        .collect()
}

#[test]
fn test_passthrough_preserves_order() {
    let hits = make_hits(&[0.9, 0.7, 0.5]);
    let reranked = PassthroughReranker.rerank("query", hits.clone());
    assert_eq!(reranked[0].similarity, 0.9);
    assert_eq!(reranked[2].similarity, 0.5);
}

#[test]
fn test_rrf_merges_two_lists() {
    let list_a = make_hits(&[0.9, 0.7]);
    let list_b = make_hits(&[0.8, 0.6]);
    let merged = ReciprocRankFusion::new(60).merge(vec![list_a, list_b]);
    assert!(!merged.is_empty(), "RRF merge should produce results");
    // Ids 0 and 1 appear in both lists — they should have higher combined scores
    let id0 = merged.iter().find(|h| h.drawer.id == "0").unwrap();
    let id1 = merged.iter().find(|h| h.drawer.id == "1").unwrap();
    // id 0 appears at rank 0 in list_a and rank 0 in list_b → highest score
    assert!(id0.similarity > id1.similarity, "id0 should outscore id1");
}

#[test]
fn test_rrf_score_formula() {
    // For k=60, a document at rank 0 in a single list: score = 1/(60+1) ≈ 0.01639
    let hits = make_hits(&[1.0]);
    let reranked = ReciprocRankFusion::new(60).rerank("q", hits);
    assert!((reranked[0].similarity - (1.0 / 61.0)).abs() < 1e-5, "RRF score formula incorrect");
}

#[test]
fn test_reranker_is_object_safe() {
    let r: Box<dyn Reranker> = Box::new(PassthroughReranker);
    let hits = make_hits(&[0.5]);
    let result = r.rerank("q", hits);
    assert_eq!(result.len(), 1);
}
