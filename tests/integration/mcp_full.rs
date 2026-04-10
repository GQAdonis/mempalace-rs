#![cfg(feature = "integration")]
//! Integration tests for MCP HTTP server running against live SurrealDB.
//! Requires mempalace server running on localhost:18080 (see docker-compose.test.yml)

// These tests hit a running server. Start with:
//   cargo run -- serve --port 18080 &

const MCP_URL: &str = "http://localhost:18080";

#[tokio::test]
async fn test_mcp_server_health() {
    let client = reqwest::Client::new();
    let resp = client
        .get(format!("{MCP_URL}/health"))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
}

#[tokio::test]
async fn test_mcp_status_tool_responds() {
    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{MCP_URL}/mcp"))
        .json(&serde_json::json!({
            "jsonrpc": "2.0", "id": 1,
            "method": "tools/call",
            "params": { "name": "mempalace_status", "arguments": {} }
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let body: serde_json::Value = resp.json().await.unwrap();
    assert!(body["result"].is_object());
}

#[tokio::test]
async fn test_mcp_list_tools_returns_19() {
    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{MCP_URL}/mcp"))
        .json(&serde_json::json!({
            "jsonrpc": "2.0", "id": 2,
            "method": "tools/list",
            "params": {}
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let body: serde_json::Value = resp.json().await.unwrap();
    let tools = body["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 19);
}
