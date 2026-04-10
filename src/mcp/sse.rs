use axum::{
    extract::State,
    response::sse::{Event, Sse},
};
use futures_util::stream;
use crate::mcp::server::AppState;
use std::convert::Infallible;

pub async fn sse_handler(
    State(_state): State<AppState>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let s = stream::once(async {
        Ok::<Event, Infallible>(Event::default().data("{\"type\":\"connected\"}"))
    });
    Sse::new(s)
}
