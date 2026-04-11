use std::sync::Arc;

pub async fn run(host: String, port: u16) -> anyhow::Result<()> {
    let addr = format!("{host}:{port}");
    println!("Starting MCP server on {addr}");

    let backend = Arc::new(
        mempalace_surreal::SurrealBackend::connect_memory("mempalace", "palace").await?,
    );
    let embedder = Arc::new(mempalace_core::embedder::NoOpEmbedder);
    let kg = Arc::new(
        mempalace_surreal::SurrealKnowledgeGraph::new_for_backend(backend.as_ref()).await?,
    );
    let state = crate::mcp::server::new_state(backend, embedder, kg);
    let app = crate::mcp::server::build_app(state);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("Listening on http://{addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
