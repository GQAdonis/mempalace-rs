// crates/mempalace-core/src/layers/layer3.rs
use crate::embedder::Embedder;
use crate::storage::{types::DrawerFilter, StorageBackend};

/// L3 — Deep Search layer.
/// Full semantic query against all drawers.
pub async fn build_search_results(
    backend: &dyn StorageBackend,
    embedder: &dyn Embedder,
    query: &str,
    wing: Option<&str>,
    room: Option<&str>,
    n: usize,
) -> anyhow::Result<String> {
    let embedding = embedder.embed(query).await?;
    let filter = DrawerFilter {
        wing: wing.map(str::to_owned),
        room: room.map(str::to_owned),
        hall: None,
    };
    // Graceful degradation: SurrealDB raises an error (not empty results) when stored
    // embeddings are NULL (e.g., during initial ingest before embeddings are computed).
    // Return an empty results block rather than propagating the error.
    let hits = match backend.search_drawers(&embedding, filter, n).await {
        Ok(h) => h,
        Err(_) => return Ok("## L3 — SEARCH RESULTS\n*(no results)*\n".to_string()),
    };
    if hits.is_empty() {
        return Ok("## L3 — SEARCH RESULTS\n*(no results)*\n".to_string());
    }

    let mut output = String::from("## L3 — SEARCH RESULTS\n");
    for hit in &hits {
        output.push_str(&format!(
            "[{:.3}] [{}/{}] {}\n",
            hit.similarity, hit.drawer.wing, hit.drawer.room, hit.drawer.content
        ));
    }
    Ok(output)
}
