use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::response::Response;
use tower::ServiceExt;
use mempalace_rs::mcp::{build_app, new_state};
use std::sync::Arc;

struct NoOpEmbedder;

#[async_trait::async_trait]
impl mempalace_core::embedder::Embedder for NoOpEmbedder {
    async fn embed(&self, _text: &str) -> anyhow::Result<Vec<f32>> {
        Ok(vec![0.0; 384])
    }
    async fn embed_batch(&self, texts: &[&str]) -> anyhow::Result<Vec<Vec<f32>>> {
        Ok(vec![vec![0.0; 384]; texts.len()])
    }
    fn dimension(&self) -> usize { 384 }
}

async fn new_state_for_test() -> mempalace_rs::mcp::AppState {
    let backend = mempalace_surreal::SurrealBackend::connect_memory("mempalace", "palace")
        .await
        .unwrap();
    let kg = mempalace_core::knowledge_graph::KnowledgeGraph::new_in_memory().unwrap();
    new_state(Arc::new(backend), Arc::new(NoOpEmbedder), Arc::new(kg))
}

#[tokio::test]
async fn test_health_endpoint_returns_200() {
    let app = build_app(new_state_for_test().await);
    let resp: Response = app
        .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_mcp_list_tools_returns_19_tools() {
    let app = build_app(new_state_for_test().await);
    let body = serde_json::json!({
        "jsonrpc": "2.0", "id": 1,
        "method": "tools/list", "params": {}
    });
    let resp: Response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&body).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let tools = json["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 19);
}

#[tokio::test]
async fn test_mempalace_status_tool_returns_palace_info() {
    let app = build_app(new_state_for_test().await);
    let body = serde_json::json!({
        "jsonrpc": "2.0", "id": 2,
        "method": "tools/call",
        "params": { "name": "mempalace_status", "arguments": {} }
    });
    let resp: Response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/mcp")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&body).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let text = json["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("total_drawers"), "got: {text}");
}

#[tokio::test]
async fn test_sse_endpoint_returns_event_stream_content_type() {
    let app = build_app(new_state_for_test().await);
    let resp: Response = app
        .oneshot(Request::builder().uri("/mcp/sse").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let ct = resp.headers().get("content-type").unwrap().to_str().unwrap();
    assert!(ct.contains("text/event-stream"), "content-type was: {ct}");
}

#[tokio::test]
async fn test_unknown_tool_returns_error() {
    let app = build_app(new_state_for_test().await);
    let body = serde_json::json!({
        "jsonrpc": "2.0", "id": 3,
        "method": "tools/call",
        "params": { "name": "nonexistent_tool", "arguments": {} }
    });
    let resp = app.oneshot(
        Request::builder()
            .method("POST")
            .uri("/mcp")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&body).unwrap()))
            .unwrap()
    ).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(json["error"].is_object(), "expected error, got: {json}");
}

#[tokio::test]
async fn test_add_drawer_missing_required_fields_returns_error() {
    let app = build_app(new_state_for_test().await);
    let body = serde_json::json!({
        "jsonrpc": "2.0", "id": 4,
        "method": "tools/call",
        "params": { "name": "mempalace_add_drawer", "arguments": {} }
    });
    let resp = app.oneshot(
        Request::builder()
            .method("POST")
            .uri("/mcp")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&body).unwrap()))
            .unwrap()
    ).await.unwrap();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(json["error"].is_object(), "expected error, got: {json}");
}

#[tokio::test]
async fn test_unknown_method_returns_error() {
    let app = build_app(new_state_for_test().await);
    let body = serde_json::json!({
        "jsonrpc": "2.0", "id": 5,
        "method": "bogus/method", "params": {}
    });
    let resp = app.oneshot(
        Request::builder()
            .method("POST")
            .uri("/mcp")
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&body).unwrap()))
            .unwrap()
    ).await.unwrap();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(json["error"].is_object(), "expected error, got: {json}");
}
