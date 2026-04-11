use std::sync::Arc;
use axum::{Router, routing::{get, post}, extract::State, response::Json};
use mempalace_core::{
    embedder::Embedder,
    knowledge_graph::KnowledgeGraphStore,
    storage::StorageBackend,
};
use crate::mcp::{handlers, sse};

#[derive(Clone)]
pub struct AppState {
    pub backend: Arc<dyn StorageBackend>,
    pub embedder: Arc<dyn Embedder>,
    pub kg: Arc<dyn KnowledgeGraphStore>,
    pub tools: Arc<Vec<Box<dyn crate::mcp::tools::McpTool>>>,
}

pub fn new_state(
    backend: Arc<dyn StorageBackend>,
    embedder: Arc<dyn Embedder>,
    kg: Arc<dyn KnowledgeGraphStore>,
) -> AppState {
    AppState {
        backend,
        embedder,
        kg,
        tools: Arc::new(handlers::all_tools()),
    }
}

pub fn build_app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/mcp", post(mcp_dispatch))
        .route("/mcp/sse", get(sse::sse_handler))
        .with_state(state)
}

async fn health() -> &'static str {
    "ok"
}

async fn mcp_dispatch(
    State(state): State<AppState>,
    Json(req): Json<serde_json::Value>,
) -> Json<serde_json::Value> {
    let method = req["method"].as_str().unwrap_or("");
    let id = req["id"].clone();
    let params = req["params"].clone();

    match method {
        "initialize" => Json(serde_json::json!({
            "jsonrpc": "2.0", "id": id,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "mempalace", "version": "1.0.0"}
            }
        })),
        "tools/list" => {
            let list: Vec<serde_json::Value> = state.tools.iter().map(|t| serde_json::json!({
                "name": t.name(),
                "description": t.description(),
                "inputSchema": t.input_schema()
            })).collect();
            Json(serde_json::json!({
                "jsonrpc": "2.0", "id": id,
                "result": { "tools": list }
            }))
        },
        "tools/call" => {
            let tool_name = params["name"].as_str().unwrap_or("");
            let args = params["arguments"].clone();
            if let Some(tool) = state.tools.iter().find(|t| t.name() == tool_name) {
                match tool.call(args, &state).await {
                    Ok(result) => Json(serde_json::json!({
                        "jsonrpc": "2.0", "id": id,
                        "result": { "content": [{"type": "text", "text": serde_json::to_string_pretty(&result).unwrap_or_default()}] }
                    })),
                    Err(e) => Json(serde_json::json!({
                        "jsonrpc": "2.0", "id": id,
                        "error": {"code": -32000, "message": e.to_string()}
                    })),
                }
            } else {
                Json(serde_json::json!({
                    "jsonrpc": "2.0", "id": id,
                    "error": {"code": -32601, "message": format!("Unknown tool: {tool_name}")}
                }))
            }
        },
        _ => Json(serde_json::json!({
            "jsonrpc": "2.0", "id": id,
            "error": {"code": -32601, "message": format!("Unknown method: {method}")}
        })),
    }
}
