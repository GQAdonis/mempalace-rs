// crates/mempalace-core/src/layers/layer2.rs
use crate::storage::{types::DrawerFilter, StorageBackend};

/// L2 — On-Demand layer.
/// Filtered retrieval by wing/room from the vector store.
pub async fn build_on_demand(
    backend: &dyn StorageBackend,
    wing: Option<&str>,
    room: Option<&str>,
    limit: usize,
) -> anyhow::Result<String> {
    let filter = DrawerFilter {
        wing: wing.map(str::to_owned),
        room: room.map(str::to_owned),
        hall: None,
    };
    let drawers = backend.list_drawers(filter, limit).await?;
    if drawers.is_empty() {
        return Ok("## L2 — ON-DEMAND\n*(no results for filter)*\n".to_string());
    }

    let mut output = String::from("## L2 — ON-DEMAND\n");
    for d in &drawers {
        output.push_str(&format!("[{}/{}] {}\n", d.wing, d.room, d.content));
    }
    Ok(output)
}
