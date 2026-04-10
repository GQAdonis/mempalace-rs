//! Embedder abstraction + FastEmbedder using all-MiniLM-L6-v2 (384 dims).

use async_trait::async_trait;

#[async_trait]
pub trait Embedder: Send + Sync {
    async fn embed(&self, text: &str) -> anyhow::Result<Vec<f32>>;
    async fn embed_batch(&self, texts: &[&str]) -> anyhow::Result<Vec<Vec<f32>>>;
    fn dimension(&self) -> usize;
}

pub struct FastEmbedder {
    inner: fastembed::TextEmbedding,
}

impl FastEmbedder {
    /// Create a new FastEmbedder using the default model (all-MiniLM-L6-v2, 384 dims).
    /// Downloads the model on first call (~25MB), then caches it.
    pub async fn new_default() -> anyhow::Result<Self> {
        let model = fastembed::TextEmbedding::try_new(Default::default())?;
        Ok(Self { inner: model })
    }
}

#[async_trait]
impl Embedder for FastEmbedder {
    async fn embed(&self, text: &str) -> anyhow::Result<Vec<f32>> {
        let mut results = self.embed_batch(&[text]).await?;
        results
            .pop()
            .ok_or_else(|| anyhow::anyhow!("empty embedding result"))
    }

    async fn embed_batch(&self, texts: &[&str]) -> anyhow::Result<Vec<Vec<f32>>> {
        let owned: Vec<String> = texts.iter().map(|s| s.to_string()).collect();
        let results = self.inner.embed(owned, None)?;
        Ok(results)
    }

    fn dimension(&self) -> usize {
        384
    }
}

/// No-op embedder — returns zero vectors. Useful for testing and CLI serve
/// when a real embedding model is not required.
pub struct NoOpEmbedder;

#[async_trait]
impl Embedder for NoOpEmbedder {
    async fn embed(&self, _text: &str) -> anyhow::Result<Vec<f32>> {
        Ok(vec![0.0; 384])
    }
    async fn embed_batch(&self, texts: &[&str]) -> anyhow::Result<Vec<Vec<f32>>> {
        Ok(vec![vec![0.0; 384]; texts.len()])
    }
    fn dimension(&self) -> usize {
        384
    }
}
