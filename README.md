# mempalace-rs

**A Rust reimplementation of [MemPalace](https://github.com/milla-jovovich/mempalace) — the highest-scoring AI memory system ever benchmarked.**

mempalace-rs preserves everything that makes the original work — the palace structure, AAAK compression, the 4-layer memory stack — while replacing Python-specific dependencies with a portable Rust core that compiles to native binaries, WebAssembly, and mobile targets alike.

---

## Why Rust

The Python version is excellent. The Rust version exists for three reasons:

**Deployment reach.** A single Rust codebase cross-compiles to server binaries, WASM modules (running in the browser or any WASM runtime), iOS/Android libraries via FFI, desktop apps (Tauri, etc.), and CLI tools. The palace travels wherever the user's AI runs — including fully offline, fully local mobile deployments.

**Performance.** AAAK compression, knowledge graph queries, and palace graph traversal are CPU-bound. Rust eliminates the Python interpreter overhead entirely. Cold start for `wake-up` (L0 + L1 generation) drops from seconds to milliseconds.

**Single binary, zero dependencies at runtime.** No Python runtime, no pip, no ChromaDB daemon. The user installs one executable.

---

## What's New vs the Python Version

### SurrealDB replaces ChromaDB + SQLite

The Python version uses ChromaDB for vector search and SQLite for the knowledge graph — two separate stores with separate connection paths.

mempalace-rs uses **SurrealDB** for both. SurrealDB is a multi-model database that handles documents, relations, and vector similarity search in a single embedded store. Benefits:

- One database file, one connection, one query language for all palace operations
- Graph traversal (wings → rooms → tunnels) expressed natively as SurrealDB graph relations rather than computed from metadata at query time
- Temporal knowledge graph triples are first-class records with `valid_from`/`valid_to` fields, queryable with SurrealQL
- Embeds as a library (`surrealdb` crate, `Surreal<Db>` with `RocksDb` engine) — no daemon, no network socket
- Same data layer compiles to WASM (using the in-memory engine) for browser deployments

### Reranking abstraction

The Python version returns raw ChromaDB cosine-distance results. mempalace-rs introduces a `Reranker` trait:

```rust
pub trait Reranker: Send + Sync {
    fn rerank(&self, query: &str, candidates: Vec<DrawerHit>) -> Vec<DrawerHit>;
}
```

Built-in implementations:

| Reranker | When to use |
|----------|-------------|
| `PassthroughReranker` | Default — returns ChromaDB/SurrealDB order unchanged |
| `ReciprocRankFusion` | Merges vector + keyword result lists without an LLM |
| `CrossEncoderReranker` | Local cross-encoder model via `candle` (optional feature flag) |
| `LlmReranker` | Any LLM-backed reranker via a configurable HTTP endpoint |

The hybrid mode that achieves 100% LongMemEval (vector search + Haiku rerank in the Python version) is modeled here as `LlmReranker` — but now composable with any provider, local or remote, and swappable without changing the search call site.

### Cross-compilation targets

| Target | Notes |
|--------|-------|
| `x86_64-unknown-linux-gnu` | Server, CI, Linux desktop |
| `aarch64-unknown-linux-gnu` | ARM servers, Raspberry Pi |
| `x86_64-apple-darwin` | macOS Intel |
| `aarch64-apple-darwin` | macOS Apple Silicon |
| `x86_64-pc-windows-msvc` | Windows native |
| `wasm32-unknown-unknown` | Browser (in-memory SurrealDB engine) |
| `wasm32-wasi` | WASM runtimes (Wasmtime, WasmEdge) |
| `aarch64-apple-ios` | iOS (static library via `cargo-lipo`) |
| `aarch64-linux-android` | Android (`.so` via `cargo-ndk`) |

Feature flags control which backend compiles in:

```toml
[features]
default = ["native"]
native  = ["surrealdb/kv-rocksdb"]   # persistent embedded store
wasm    = ["surrealdb/kv-mem"]        # in-memory store for WASM targets
mobile  = ["surrealdb/kv-rocksdb"]   # same as native, different FFI surface
```

---

## How It Works

> Full architecture detail lives in the Python original's README. This section covers the Rust-specific shape.

### The Palace Structure

```
~/.mempalace/palace/              ← SurrealDB store root
~/.mempalace/identity.txt         ← Layer 0 identity text
~/.mempalace/config.json          ← Global config
~/.mempalace/wing_config.json     ← Wing/keyword mappings
~/.mempalace/agents/              ← Specialist agent definitions
```

The palace hierarchy maps directly to SurrealDB records:

```
wing:kai → room:kai_auth → drawer:<id>
                         ↕ (tunnel)
wing:driftwood → room:dw_auth → drawer:<id>
```

Rooms sharing a name across wings are connected as SurrealDB graph edges — tunnels are a `RELATE` statement, not a computed join.

### 4-Layer Memory Stack

| Layer | What | Tokens | When |
|-------|------|--------|------|
| L0 | Identity (`identity.txt`) | ~100 | Always |
| L1 | Essential story (top-weighted drawers by room) | ~500–800 | Always (wake-up) |
| L2 | On-demand wing/room retrieval | ~200–500 | When topic surfaces |
| L3 | Full semantic search | Unlimited | On explicit query |

### AAAK Compression

A lossless 30x compression dialect — any LLM reads it natively, no decoder required. Format:

```
HEADER: wing|room|date|source
BODY:   0:ENTITY1+ENTITY2|topic1_topic2|"key quote"|emotion_codes|FLAGS
```

Emotion codes: `vul joy fear trust grief wonder rage love hope anx exhaust convict passion`

Flags: `DECISION ORIGIN CORE SENSITIVE PIVOT GENESIS TECHNICAL`

The Rust encoder is a zero-allocation pass over the input text — topic extraction, emotion detection, flag detection, and key sentence extraction run in a single scan.

### MCP Server

Same 19 tools as the Python version, exposed over stdio transport:

**Palace (read):** `mempalace_status` · `mempalace_list_wings` · `mempalace_list_rooms` · `mempalace_get_taxonomy` · `mempalace_search` · `mempalace_check_duplicate` · `mempalace_get_aaak_spec`

**Palace (write):** `mempalace_add_drawer` · `mempalace_delete_drawer`

**Knowledge Graph:** `mempalace_kg_query` · `mempalace_kg_add` · `mempalace_kg_invalidate` · `mempalace_kg_timeline` · `mempalace_kg_stats`

**Navigation:** `mempalace_traverse` · `mempalace_find_tunnels` · `mempalace_graph_stats`

**Agent Diary:** `mempalace_diary_write` · `mempalace_diary_read`

```bash
# Claude Code
claude mcp add mempalace -- mempalace-rs mcp

# Or with a custom palace path
claude mcp add mempalace -- mempalace-rs mcp --palace /path/to/palace
```

### Chat Format Support

Normalizes 5 export formats to a standard transcript before chunking:

- Claude Code JSONL
- Claude.ai JSON export
- ChatGPT `conversations.json`
- Slack JSON export
- Plain text (paragraph or `>` marker chunking)

---

## Quick Start

```bash
cargo install mempalace-rs

# One-time setup
mempalace-rs init ~/projects/myapp

# Mine your data
mempalace-rs mine ~/projects/myapp
mempalace-rs mine ~/chats/ --mode convos
mempalace-rs mine ~/chats/ --mode convos --wing myapp

# Search
mempalace-rs search "why did we switch to GraphQL"
mempalace-rs search "auth decisions" --wing myapp

# Wake-up context for any LLM
mempalace-rs wake-up > context.txt

# Status
mempalace-rs status
```

---

## Building

```bash
# Standard native build
cargo build --release

# WebAssembly (browser)
rustup target add wasm32-unknown-unknown
cargo build --target wasm32-unknown-unknown --no-default-features --features wasm --release

# WebAssembly (WASI runtime)
rustup target add wasm32-wasi
cargo build --target wasm32-wasi --no-default-features --features wasm --release

# iOS (requires macOS + Xcode)
cargo install cargo-lipo
rustup target add aarch64-apple-ios x86_64-apple-ios
cargo lipo --release

# Android (requires NDK)
cargo install cargo-ndk
rustup target add aarch64-linux-android
cargo ndk -t arm64-v8a build --release
```

---

## Configuration

### `~/.mempalace/config.json`

```json
{
  "palace_path": "~/.mempalace/palace",
  "collection_name": "mempalace_drawers",
  "people_map": { "Kai": "KAI", "Priya": "PRI" },
  "reranker": "passthrough"
}
```

`reranker` options: `"passthrough"` · `"rrf"` · `"cross_encoder"` · `"llm"`

For `"llm"` reranker, add:

```json
{
  "reranker": "llm",
  "reranker_endpoint": "https://api.anthropic.com/v1/messages",
  "reranker_model": "claude-haiku-4-5-20251001"
}
```

### `~/.mempalace/wing_config.json`

```json
{
  "default_wing": "wing_general",
  "wings": {
    "wing_kai": { "type": "person", "keywords": ["kai", "kai's"] },
    "wing_driftwood": { "type": "project", "keywords": ["driftwood", "analytics"] }
  }
}
```

---

## Python Version Compatibility

mempalace-rs reads palaces created by the Python version. The SurrealDB store is the new default for fresh installs; a migration command imports an existing ChromaDB palace:

```bash
mempalace-rs migrate --from-chromadb ~/.mempalace/palace --to ~/.mempalace/palace_rs
```

---

## Benchmarks

Identical test harnesses to the Python version. Target scores:

| Benchmark | Python score | Rust target |
|-----------|-------------|-------------|
| LongMemEval R@5 (raw) | 96.6% | ≥ 96.6% |
| LongMemEval R@5 (+ reranker) | 100% | 100% |
| Palace structure impact | +34% R@10 | +34% R@10 |

Benchmark runners: `benches/` (Criterion for micro-benchmarks) and `benchmarks/` (end-to-end, compatible with Python originals in `~/Projects/references/baseline/mempalace/benchmarks/`).

---

## License

MIT — same as the Python original.
