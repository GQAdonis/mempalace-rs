# ── Stage 1: dependency cache ──────────────────────────────────────────────────
# cargo-chef computes a recipe from Cargo.toml/Cargo.lock, then pre-builds all
# dependencies in a separate layer. Application code changes don't bust this layer.
FROM rust:1.87-slim-bookworm AS chef
RUN cargo install cargo-chef --locked
WORKDIR /app

FROM chef AS planner
COPY Cargo.toml Cargo.lock* ./
COPY src/ src/
RUN cargo chef prepare --recipe-path recipe.json

# ── Stage 2: build ─────────────────────────────────────────────────────────────
FROM chef AS builder

# System deps for SurrealDB's RocksDB engine and TLS
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    clang \
    libclang-dev \
    && rm -rf /var/lib/apt/lists/*

COPY --from=planner /app/recipe.json recipe.json

# Build dependencies only (cached layer)
# Features:
#   http-server  — exposes MCP tools over HTTP with SSE streaming
#   surreal-ws   — connects to SurrealDB server via WebSocket (not embedded)
#   pg           — optional PostgreSQL backend for embeddings (pgvector)
ARG FEATURES="http-server,surreal-ws"
RUN cargo chef cook --release --no-default-features --features "${FEATURES}" --recipe-path recipe.json

# Build the application
COPY Cargo.toml Cargo.lock* ./
COPY src/ src/
RUN cargo build --release --no-default-features --features "${FEATURES}"

# ── Stage 3: runtime ───────────────────────────────────────────────────────────
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

# Non-root user
RUN useradd --uid 1001 --create-home mempalace
USER mempalace
WORKDIR /home/mempalace

COPY --from=builder /app/target/release/mempalace-rs /usr/local/bin/mempalace-rs

# ── Runtime configuration ──────────────────────────────────────────────────────
# Palace storage path (bind-mount a volume here in production)
ENV MEMPALACE_PALACE_PATH=/home/mempalace/.mempalace/palace

# HTTP server
ENV MEMPALACE_HTTP_HOST=0.0.0.0
ENV MEMPALACE_HTTP_PORT=8080

# SurrealDB connection (used when surreal-ws feature is active)
# Override at runtime: -e SURREAL_URL=ws://surrealdb:8000/rpc
ENV SURREAL_URL=ws://localhost:8000/rpc
ENV SURREAL_USER=root
ENV SURREAL_PASS=root
ENV SURREAL_NS=mempalace
ENV SURREAL_DB=palace

# PostgreSQL connection (used when pg feature is active)
# Override at runtime: -e DATABASE_URL=postgres://user:pass@postgres:5432/mempalace
ENV DATABASE_URL=""

# Reranker: passthrough | rrf | cross_encoder | llm
ENV MEMPALACE_RERANKER=passthrough

# LLM reranker endpoint (only used when MEMPALACE_RERANKER=llm)
ENV MEMPALACE_RERANKER_ENDPOINT=""
ENV MEMPALACE_RERANKER_MODEL=""

# Palace path volume — user data lives here
VOLUME ["/home/mempalace/.mempalace"]

EXPOSE 8080

# ── Streaming note ─────────────────────────────────────────────────────────────
# The HTTP server uses SSE (Server-Sent Events) for streaming MCP responses.
# Ensure reverse proxies (nginx, Caddy, ALB) disable response buffering:
#   nginx:   proxy_buffering off;
#   Caddy:   flush_interval -1
#   ALB:     idle_timeout >= 60s, streaming enabled

HEALTHCHECK --interval=15s --timeout=5s --start-period=10s --retries=3 \
    CMD ["mempalace-rs", "health"]

ENTRYPOINT ["mempalace-rs"]
CMD ["serve"]
