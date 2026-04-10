use mempalace_core::embedder::{Embedder, FastEmbedder};
use std::sync::OnceLock;

// Shared embedder — avoids concurrent model-file lock contention during tests.
static EMBEDDER: OnceLock<FastEmbedder> = OnceLock::new();

async fn embedder() -> &'static FastEmbedder {
    if let Some(e) = EMBEDDER.get() {
        return e;
    }
    let e = FastEmbedder::new_default().await.unwrap();
    EMBEDDER.get_or_init(|| e)
}

#[tokio::test]
async fn test_embed_returns_correct_dimension() {
    let embedder = embedder().await;
    let vec = embedder.embed("hello world").await.unwrap();
    assert_eq!(vec.len(), 384); // all-MiniLM-L6-v2 produces 384 dims
}

#[tokio::test]
async fn test_similar_texts_have_higher_similarity() {
    let embedder = embedder().await;
    let a = embedder.embed("auth migration to Clerk").await.unwrap();
    let b = embedder
        .embed("switching authentication to Clerk")
        .await
        .unwrap();
    let c = embedder.embed("bake chocolate cake").await.unwrap();
    let sim_ab = cosine_similarity(&a, &b);
    let sim_ac = cosine_similarity(&a, &c);
    assert!(
        sim_ab > sim_ac,
        "Similar auth texts should score higher than unrelated text"
    );
}

fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let mag_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let mag_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    dot / (mag_a * mag_b)
}

#[tokio::test]
async fn test_dimension_method() {
    assert_eq!(embedder().await.dimension(), 384);
}

#[tokio::test]
async fn test_embed_batch() {
    let embedder = embedder().await;
    let texts = vec!["hello", "world", "rust"];
    let results = embedder.embed_batch(&texts).await.unwrap();
    assert_eq!(results.len(), 3);
    for v in &results {
        assert_eq!(v.len(), 384);
    }
}
