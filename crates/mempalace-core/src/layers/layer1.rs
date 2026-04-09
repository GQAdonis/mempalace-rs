// crates/mempalace-core/src/layers/layer1.rs
use crate::storage::{types::DrawerFilter, StorageBackend};
use std::collections::HashMap;

const MAX_DRAWERS: usize = 15;
const MAX_CHARS: usize = 3200;

/// L1 — Essential Story (~500-800 tokens).
/// Loads the top-weighted drawers grouped by room. Always loaded at wake-up.
pub async fn build_essential_story(backend: &dyn StorageBackend) -> anyhow::Result<String> {
    let drawers = backend
        .list_drawers(DrawerFilter::default(), MAX_DRAWERS)
        .await?;
    if drawers.is_empty() {
        return Ok("## L1 — ESSENTIAL STORY\n*(no memories yet)*\n".to_string());
    }

    // Group by room
    let mut by_room: HashMap<String, Vec<String>> = HashMap::new();
    for d in &drawers {
        by_room
            .entry(d.room.clone())
            .or_default()
            .push(d.content.clone());
    }

    let mut output = String::from("## L1 — ESSENTIAL STORY\n");
    let mut chars = 0usize;

    for (room, contents) in &by_room {
        if chars >= MAX_CHARS {
            break;
        }
        let room_header = format!("\n### {room}\n");
        chars += room_header.len();
        output.push_str(&room_header);
        for content in contents {
            if chars >= MAX_CHARS {
                break;
            }
            let snippet = if content.len() > 200 {
                &content[..200]
            } else {
                content.as_str()
            };
            output.push_str(snippet);
            output.push('\n');
            chars += snippet.len();
        }
    }

    Ok(output)
}
