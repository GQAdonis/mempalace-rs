use async_trait::async_trait;
use sha2::{Digest, Sha256};
use mempalace_core::{
    palace_graph::PalaceGraph,
    storage::types::{Drawer, DrawerFilter},
};
use uuid::Uuid;
use chrono::Utc;

use super::tools::{McpTool, AAAK_SPEC, PALACE_PROTOCOL};
use super::server::AppState;

// ── Helpers ────────────────────────────────────────────────────────────────────

fn sha256_hex(s: &str) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    hex::encode(h.finalize())
}

fn required_str<'a>(args: &'a serde_json::Value, key: &str) -> anyhow::Result<&'a str> {
    args[key].as_str().ok_or_else(|| anyhow::anyhow!("missing required argument: {key}"))
}

fn opt_str(v: &serde_json::Value, key: &str) -> Option<String> {
    v[key].as_str().map(str::to_owned)
}

fn opt_usize(v: &serde_json::Value, key: &str, default: usize) -> usize {
    v[key].as_u64().map(|n| n as usize).unwrap_or(default)
}

// ── 1. MempalaceStatus ─────────────────────────────────────────────────────────

pub struct MempalaceStatus;

#[async_trait]
impl McpTool for MempalaceStatus {
    fn name(&self) -> &'static str { "mempalace_status" }
    fn description(&self) -> &'static str {
        "Return palace overview: total drawers, wings, rooms, plus the AAAK dialect spec and memory protocol."
    }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({"type": "object", "properties": {}, "required": []})
    }
    async fn call(&self, _args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let total_drawers = ctx.backend.drawer_count().await?;
        let wings = ctx.backend.list_wings().await?;
        let rooms = ctx.backend.list_rooms(None).await?;

        let wings_map: serde_json::Value = wings.iter()
            .map(|w| (w.name.clone(), serde_json::json!(w.count)))
            .collect::<serde_json::Map<_, _>>()
            .into();

        let rooms_map: serde_json::Value = rooms.iter()
            .map(|r| (r.name.clone(), serde_json::json!(r.count)))
            .collect::<serde_json::Map<_, _>>()
            .into();

        Ok(serde_json::json!({
            "total_drawers": total_drawers,
            "wings": wings_map,
            "rooms": rooms_map,
            "protocol": PALACE_PROTOCOL,
            "aaak_dialect": AAAK_SPEC,
        }))
    }
}

// ── 2. MempalaceListWings ──────────────────────────────────────────────────────

pub struct MempalaceListWings;

#[async_trait]
impl McpTool for MempalaceListWings {
    fn name(&self) -> &'static str { "mempalace_list_wings" }
    fn description(&self) -> &'static str { "List all wings (top-level namespaces) in the palace." }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({"type": "object", "properties": {}, "required": []})
    }
    async fn call(&self, _args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let wings = ctx.backend.list_wings().await?;
        let list: Vec<serde_json::Value> = wings.iter()
            .map(|w| serde_json::json!({"name": w.name, "count": w.count}))
            .collect();
        Ok(serde_json::json!({"wings": list}))
    }
}

// ── 3. MempalaceListRooms ──────────────────────────────────────────────────────

pub struct MempalaceListRooms;

#[async_trait]
impl McpTool for MempalaceListRooms {
    fn name(&self) -> &'static str { "mempalace_list_rooms" }
    fn description(&self) -> &'static str { "List rooms (topic namespaces), optionally filtered by wing." }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "wing": {"type": "string", "description": "Filter rooms to this wing (optional)"}
            },
            "required": []
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let wing = opt_str(&args, "wing");
        let rooms = ctx.backend.list_rooms(wing.as_deref()).await?;
        let list: Vec<serde_json::Value> = rooms.iter()
            .map(|r| serde_json::json!({"name": r.name, "wing": r.wing, "count": r.count}))
            .collect();
        Ok(serde_json::json!({"rooms": list}))
    }
}

// ── 4. MempalaceGetTaxonomy ────────────────────────────────────────────────────

pub struct MempalaceGetTaxonomy;

#[async_trait]
impl McpTool for MempalaceGetTaxonomy {
    fn name(&self) -> &'static str { "mempalace_get_taxonomy" }
    fn description(&self) -> &'static str { "Return full palace taxonomy: { wing: { room: count } }." }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({"type": "object", "properties": {}, "required": []})
    }
    async fn call(&self, _args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let rooms = ctx.backend.list_rooms(None).await?;
        let mut taxonomy: serde_json::Map<String, serde_json::Value> = serde_json::Map::new();
        for r in &rooms {
            let wing_entry = taxonomy
                .entry(r.wing.clone())
                .or_insert_with(|| serde_json::json!({}));
            if let Some(wing_map) = wing_entry.as_object_mut() {
                *wing_map.entry(r.name.clone()).or_insert(serde_json::Value::Null) = r.count.into();
            }
        }
        Ok(serde_json::json!({"taxonomy": taxonomy}))
    }
}

// ── 5. MempalaceSearch ────────────────────────────────────────────────────────

pub struct MempalaceSearch;

#[async_trait]
impl McpTool for MempalaceSearch {
    fn name(&self) -> &'static str { "mempalace_search" }
    fn description(&self) -> &'static str {
        "Semantic search across all drawers. Returns ranked results with similarity scores."
    }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "query": {"type": "string", "description": "Search query text"},
                "limit": {"type": "integer", "description": "Max results to return (default 5)"},
                "wing":  {"type": "string", "description": "Restrict search to this wing"},
                "room":  {"type": "string", "description": "Restrict search to this room"}
            },
            "required": ["query"]
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let query = args["query"].as_str().unwrap_or("");
        let limit = opt_usize(&args, "limit", 5);
        let filter = DrawerFilter {
            wing: opt_str(&args, "wing"),
            room: opt_str(&args, "room"),
            hall: None,
        };
        let embedding = ctx.embedder.embed(query).await?;
        let hits = ctx.backend.search_drawers(&embedding, filter, limit).await?;
        let results: Vec<serde_json::Value> = hits.iter().map(|h| serde_json::json!({
            "id": h.drawer.id,
            "content": h.drawer.content,
            "wing": h.drawer.wing,
            "room": h.drawer.room,
            "similarity": h.similarity,
        })).collect();
        Ok(serde_json::json!({"results": results}))
    }
}

// ── 6. MempalaceCheckDuplicate ────────────────────────────────────────────────

pub struct MempalaceCheckDuplicate;

#[async_trait]
impl McpTool for MempalaceCheckDuplicate {
    fn name(&self) -> &'static str { "mempalace_check_duplicate" }
    fn description(&self) -> &'static str { "Check whether content already exists in the palace (SHA-256 dedup)." }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "content": {"type": "string", "description": "Text content to check"}
            },
            "required": ["content"]
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let content = args["content"].as_str().unwrap_or("");
        let hash = sha256_hex(content);
        let is_dup = ctx.backend.check_duplicate(&hash).await?;
        Ok(serde_json::json!({"is_duplicate": is_dup, "content_hash": hash}))
    }
}

// ── 7. MempalaceGetAaakSpec ───────────────────────────────────────────────────

pub struct MempalaceGetAaakSpec;

#[async_trait]
impl McpTool for MempalaceGetAaakSpec {
    fn name(&self) -> &'static str { "mempalace_get_aaak_spec" }
    fn description(&self) -> &'static str { "Return the AAAK compression dialect specification." }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({"type": "object", "properties": {}, "required": []})
    }
    async fn call(&self, _args: serde_json::Value, _ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        Ok(serde_json::json!({"spec": AAAK_SPEC}))
    }
}

// ── 8. MempalaceAddDrawer ─────────────────────────────────────────────────────

pub struct MempalaceAddDrawer;

#[async_trait]
impl McpTool for MempalaceAddDrawer {
    fn name(&self) -> &'static str { "mempalace_add_drawer" }
    fn description(&self) -> &'static str {
        "Store a new memory drawer in the palace. Deduplicates by content hash before inserting."
    }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "wing":        {"type": "string", "description": "Wing name"},
                "room":        {"type": "string", "description": "Room name"},
                "content":     {"type": "string", "description": "Verbatim content to store"},
                "source_file": {"type": "string", "description": "Source file path (optional)"},
                "hall":        {"type": "string", "description": "Hall type (default: hall_facts)"}
            },
            "required": ["wing", "room", "content"]
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let wing    = required_str(&args, "wing")?.to_owned();
        let room    = required_str(&args, "room")?.to_owned();
        let content = required_str(&args, "content")?.to_owned();
        let hall    = args["hall"].as_str().unwrap_or("hall_facts").to_owned();
        let source_file = opt_str(&args, "source_file");

        // Dedup check
        let hash = sha256_hex(&content);
        if ctx.backend.check_duplicate(&hash).await? {
            return Ok(serde_json::json!({"success": false, "reason": "duplicate"}));
        }

        let drawer = Drawer {
            id: Uuid::new_v4().to_string(),
            content: content.clone(),
            wing: wing.clone(),
            room: room.clone(),
            hall,
            source_file,
            date: Some(Utc::now().format("%Y-%m-%d").to_string()),
            importance: 3.0,
            embedding: None,
        };

        let id = ctx.backend.add_drawer(drawer).await?;
        Ok(serde_json::json!({"success": true, "drawer_id": id, "wing": wing, "room": room}))
    }
}

// ── 9. MempalaceDeleteDrawer ──────────────────────────────────────────────────

pub struct MempalaceDeleteDrawer;

#[async_trait]
impl McpTool for MempalaceDeleteDrawer {
    fn name(&self) -> &'static str { "mempalace_delete_drawer" }
    fn description(&self) -> &'static str { "Delete a drawer from the palace by ID." }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "drawer_id": {"type": "string", "description": "UUID of the drawer to delete"}
            },
            "required": ["drawer_id"]
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let drawer_id = required_str(&args, "drawer_id")?.to_owned();
        ctx.backend.delete_drawer(&drawer_id).await?;
        Ok(serde_json::json!({"success": true, "drawer_id": drawer_id}))
    }
}

// ── 10. MempalaceKgQuery ──────────────────────────────────────────────────────

pub struct MempalaceKgQuery;

#[async_trait]
impl McpTool for MempalaceKgQuery {
    fn name(&self) -> &'static str { "mempalace_kg_query" }
    fn description(&self) -> &'static str {
        "Query knowledge graph facts for a named entity. Supports point-in-time and direction filters."
    }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "entity":    {"type": "string", "description": "Entity name to query"},
                "as_of":     {"type": "string", "description": "ISO date for point-in-time query (optional)"},
                "direction": {"type": "string", "description": "outgoing | incoming | both (default: both)"}
            },
            "required": ["entity"]
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let entity    = required_str(&args, "entity")?;
        let as_of     = opt_str(&args, "as_of");
        let direction = args["direction"].as_str().unwrap_or("both");
        let facts = ctx.kg.query_entity(entity, as_of.as_deref(), direction).await?;
        let count = facts.len();
        let facts_json: Vec<serde_json::Value> = facts.iter().map(|f| serde_json::json!({
            "id": f.id,
            "subject": f.subject,
            "predicate": f.predicate,
            "object": f.object,
            "valid_from": f.valid_from,
            "valid_to": f.valid_to,
            "confidence": f.confidence,
            "current": f.current,
        })).collect();
        Ok(serde_json::json!({"entity": entity, "facts": facts_json, "count": count}))
    }
}

// ── 11. MempalaceKgAdd ────────────────────────────────────────────────────────

pub struct MempalaceKgAdd;

#[async_trait]
impl McpTool for MempalaceKgAdd {
    fn name(&self) -> &'static str { "mempalace_kg_add" }
    fn description(&self) -> &'static str { "Add a fact triple to the knowledge graph." }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "subject":       {"type": "string"},
                "predicate":     {"type": "string"},
                "object":        {"type": "string"},
                "valid_from":    {"type": "string", "description": "ISO date (optional)"},
                "source_closet": {"type": "string", "description": "Source closet reference (optional)"}
            },
            "required": ["subject", "predicate", "object"]
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let subject       = required_str(&args, "subject")?;
        let predicate     = required_str(&args, "predicate")?;
        let object        = required_str(&args, "object")?;
        let valid_from    = opt_str(&args, "valid_from");
        let source_closet = opt_str(&args, "source_closet");
        ctx.kg.add_triple(
            subject, predicate, object,
            valid_from.as_deref(), None,
            1.0,
            source_closet.as_deref(), None,
        ).await?;
        Ok(serde_json::json!({
            "success": true,
            "fact": format!("{subject} \u{2192} {predicate} \u{2192} {object}")
        }))
    }
}

// ── 12. MempalaceKgInvalidate ─────────────────────────────────────────────────

pub struct MempalaceKgInvalidate;

#[async_trait]
impl McpTool for MempalaceKgInvalidate {
    fn name(&self) -> &'static str { "mempalace_kg_invalidate" }
    fn description(&self) -> &'static str { "Mark a knowledge graph triple as no longer valid." }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "subject":   {"type": "string"},
                "predicate": {"type": "string"},
                "object":    {"type": "string"},
                "ended":     {"type": "string", "description": "ISO date when fact ended (optional)"}
            },
            "required": ["subject", "predicate", "object"]
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let subject   = required_str(&args, "subject")?;
        let predicate = required_str(&args, "predicate")?;
        let object    = required_str(&args, "object")?;
        let ended     = opt_str(&args, "ended");
        ctx.kg.invalidate(subject, predicate, object, ended.as_deref()).await?;
        Ok(serde_json::json!({
            "success": true,
            "fact": format!("{subject} \u{2192} {predicate} \u{2192} {object}"),
            "ended": ended,
        }))
    }
}

// ── 13. MempalaceKgTimeline ───────────────────────────────────────────────────

pub struct MempalaceKgTimeline;

#[async_trait]
impl McpTool for MempalaceKgTimeline {
    fn name(&self) -> &'static str { "mempalace_kg_timeline" }
    fn description(&self) -> &'static str {
        "Return a chronological timeline of knowledge graph facts for an entity (or all facts)."
    }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "entity": {"type": "string", "description": "Entity name (optional; omit for all)"}
            },
            "required": []
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let entity = opt_str(&args, "entity");
        let facts  = ctx.kg.timeline(entity.as_deref()).await?;
        let count  = facts.len();
        let tl: Vec<serde_json::Value> = facts.iter().map(|f| serde_json::json!({
            "subject": f.subject,
            "predicate": f.predicate,
            "object": f.object,
            "valid_from": f.valid_from,
            "valid_to": f.valid_to,
            "current": f.current,
        })).collect();
        Ok(serde_json::json!({
            "entity": entity.unwrap_or_else(|| "all".to_owned()),
            "timeline": tl,
            "count": count,
        }))
    }
}

// ── 14. MempalaceKgStats ──────────────────────────────────────────────────────

pub struct MempalaceKgStats;

#[async_trait]
impl McpTool for MempalaceKgStats {
    fn name(&self) -> &'static str { "mempalace_kg_stats" }
    fn description(&self) -> &'static str { "Return aggregate statistics about the knowledge graph." }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({"type": "object", "properties": {}, "required": []})
    }
    async fn call(&self, _args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let stats = ctx.kg.stats().await?;
        Ok(serde_json::json!({
            "entities": stats.entities,
            "triples": stats.triples,
            "predicates": stats.predicates,
        }))
    }
}

// ── 15. MempalaceTraverse ─────────────────────────────────────────────────────

pub struct MempalaceTraverse;

#[async_trait]
impl McpTool for MempalaceTraverse {
    fn name(&self) -> &'static str { "mempalace_traverse" }
    fn description(&self) -> &'static str {
        "BFS-traverse the palace graph starting from a room, up to max_hops."
    }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "start_room": {"type": "string", "description": "Starting room slug"},
                "max_hops":   {"type": "integer", "description": "Max BFS hops (default 2)"}
            },
            "required": ["start_room"]
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let start_room = required_str(&args, "start_room")?;
        let max_hops   = opt_usize(&args, "max_hops", 2);
        let graph = PalaceGraph::build(&*ctx.backend).await?;
        let nodes = graph.traverse(start_room, max_hops);
        let count = nodes.len();
        let nodes_json: Vec<serde_json::Value> = nodes.iter().map(|n| serde_json::json!({
            "room": n.room,
            "wing": n.wing,
            "hop": n.hop,
        })).collect();
        Ok(serde_json::json!({"start_room": start_room, "nodes": nodes_json, "count": count}))
    }
}

// ── 16. MempalaceFindTunnels ──────────────────────────────────────────────────

pub struct MempalaceFindTunnels;

#[async_trait]
impl McpTool for MempalaceFindTunnels {
    fn name(&self) -> &'static str { "mempalace_find_tunnels" }
    fn description(&self) -> &'static str {
        "Find rooms that appear in multiple wings (cross-wing tunnels)."
    }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "wing_a": {"type": "string", "description": "First wing filter (optional)"},
                "wing_b": {"type": "string", "description": "Second wing filter (optional)"}
            },
            "required": []
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let wing_a = opt_str(&args, "wing_a");
        let wing_b = opt_str(&args, "wing_b");
        let graph   = PalaceGraph::build(&*ctx.backend).await?;
        let tunnels = graph.find_tunnels(wing_a.as_deref(), wing_b.as_deref());
        let count   = tunnels.len();
        let list: Vec<serde_json::Value> = tunnels.iter().map(|t| serde_json::json!({
            "room": t.room,
            "wings": t.wings,
        })).collect();
        Ok(serde_json::json!({"tunnels": list, "count": count}))
    }
}

// ── 17. MempalaceGraphStats ───────────────────────────────────────────────────

pub struct MempalaceGraphStats;

#[async_trait]
impl McpTool for MempalaceGraphStats {
    fn name(&self) -> &'static str { "mempalace_graph_stats" }
    fn description(&self) -> &'static str { "Return aggregate statistics about the palace graph." }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({"type": "object", "properties": {}, "required": []})
    }
    async fn call(&self, _args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let graph = PalaceGraph::build(&*ctx.backend).await?;
        let s = graph.stats();
        Ok(serde_json::json!({
            "total_drawers": s.total_drawers,
            "total_rooms":   s.total_rooms,
            "total_wings":   s.total_wings,
            "tunnel_rooms":  s.tunnel_rooms,
        }))
    }
}

// ── 18. MempalaceDiaryWrite ───────────────────────────────────────────────────

pub struct MempalaceDiaryWrite;

#[async_trait]
impl McpTool for MempalaceDiaryWrite {
    fn name(&self) -> &'static str { "mempalace_diary_write" }
    fn description(&self) -> &'static str { "Write a diary entry for an agent into the palace." }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "agent_name": {"type": "string", "description": "Name of the agent"},
                "entry":      {"type": "string", "description": "Diary entry text"},
                "topic":      {"type": "string", "description": "Topic tag (default: general)"}
            },
            "required": ["agent_name", "entry"]
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let agent_name = required_str(&args, "agent_name")?;
        let entry      = required_str(&args, "entry")?.to_owned();
        let topic      = args["topic"].as_str().unwrap_or("general").to_owned();

        let wing = format!("wing_{}", agent_name.to_lowercase().replace(' ', "_"));
        let drawer = Drawer {
            id: Uuid::new_v4().to_string(),
            content: entry,
            wing: wing.clone(),
            room: "diary".to_owned(),
            hall: "hall_events".to_owned(),
            source_file: None,
            date: Some(Utc::now().format("%Y-%m-%d").to_string()),
            importance: 3.0,
            embedding: None,
        };
        let entry_id = ctx.backend.add_drawer(drawer).await?;
        Ok(serde_json::json!({
            "success": true,
            "entry_id": entry_id,
            "agent": agent_name,
            "topic": topic,
        }))
    }
}

// ── 19. MempalaceDiaryRead ────────────────────────────────────────────────────

pub struct MempalaceDiaryRead;

#[async_trait]
impl McpTool for MempalaceDiaryRead {
    fn name(&self) -> &'static str { "mempalace_diary_read" }
    fn description(&self) -> &'static str { "Read recent diary entries for an agent." }
    fn input_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "agent_name": {"type": "string", "description": "Name of the agent"},
                "last_n":     {"type": "integer", "description": "Number of recent entries (default 10)"}
            },
            "required": ["agent_name"]
        })
    }
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value> {
        let agent_name = required_str(&args, "agent_name")?;
        let last_n     = opt_usize(&args, "last_n", 10);

        let wing = format!("wing_{}", agent_name.to_lowercase().replace(' ', "_"));
        let filter = DrawerFilter {
            wing: Some(wing),
            room: Some("diary".to_owned()),
            hall: None,
        };
        let drawers = ctx.backend.list_drawers(filter, last_n).await?;
        let count   = drawers.len();
        let entries: Vec<serde_json::Value> = drawers.iter().map(|d| serde_json::json!({
            "content": d.content,
            "date": d.date,
        })).collect();
        Ok(serde_json::json!({
            "agent": agent_name,
            "entries": entries,
            "count": count,
        }))
    }
}

// ── Registry ──────────────────────────────────────────────────────────────────

pub fn all_tools() -> Vec<Box<dyn super::tools::McpTool>> {
    vec![
        Box::new(MempalaceStatus),
        Box::new(MempalaceListWings),
        Box::new(MempalaceListRooms),
        Box::new(MempalaceGetTaxonomy),
        Box::new(MempalaceSearch),
        Box::new(MempalaceCheckDuplicate),
        Box::new(MempalaceGetAaakSpec),
        Box::new(MempalaceAddDrawer),
        Box::new(MempalaceDeleteDrawer),
        Box::new(MempalaceKgQuery),
        Box::new(MempalaceKgAdd),
        Box::new(MempalaceKgInvalidate),
        Box::new(MempalaceKgTimeline),
        Box::new(MempalaceKgStats),
        Box::new(MempalaceTraverse),
        Box::new(MempalaceFindTunnels),
        Box::new(MempalaceGraphStats),
        Box::new(MempalaceDiaryWrite),
        Box::new(MempalaceDiaryRead),
    ]
}
