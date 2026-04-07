# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Purpose

`mempalace-rs` is a Rust reimplementation of [MemPalace](https://github.com/milla-jovovich/mempalace) — the highest-scoring AI memory system ever benchmarked (96.6% LongMemEval R@5, zero API calls). The Python version lives at `~/Projects/references/baseline/mempalace/` and is the authoritative reference.

The system organizes AI conversation memories into a hierarchical "palace" structure: **wings** (people/projects) → **rooms** (named topics) → **closets** (compressed summaries) → **drawers** (verbatim content). This structure alone delivers a +34% retrieval improvement over flat search.

## Commands

```bash
# Build
cargo build
cargo build --release

# Run tests
cargo test
cargo test <test_name>          # single test
cargo test -- --nocapture       # show println! output

# Lint
cargo clippy
cargo clippy -- -D warnings

# Format
cargo fmt
cargo fmt -- --check            # check without modifying

# Run
cargo run -- <subcommand>
```

## Architecture (Python Reference → Rust Target)

The Python package has these core modules, each of which needs a Rust equivalent:

### Storage Layer
- **ChromaDB** (`searcher.py`, `layers.py`) — semantic vector search. Every memory is a "drawer" stored in a ChromaDB collection called `mempalace_drawers` with metadata: `wing`, `room`, `hall`, `source_file`, `date`, `importance`. The Rust port should use an equivalent embedding + vector store (e.g., `hnswlib`, `lancedb`, or a ChromaDB HTTP client).
- **SQLite** (`knowledge_graph.py`) — temporal entity-relationship graph. Two tables: `entities` (id, name, type, properties) and `triples` (subject, predicate, object, valid_from, valid_to, confidence). Triples with `valid_to IS NULL` are current facts. Use `rusqlite` or `sqlx`.

### Memory Stack (4 layers, `layers.py`)
- **L0 — Identity** (~100 tokens): reads `~/.mempalace/identity.txt`. Always loaded.
- **L1 — Essential Story** (~500-800 tokens): auto-generated from top-weighted drawers, grouped by room. Always loaded at wake-up.
- **L2 — On-Demand**: filtered retrieval by wing/room from vector store.
- **L3 — Deep Search**: full semantic query against all drawers.

### Compression Engine (`dialect.py`)
AAAK is the core differentiator: a lossless 30x compression dialect readable by any LLM without a decoder. Format:
```
HEADER: wing|room|date|source
CONTENT: 0:ENTITY1+ENTITY2|topic1_topic2|"key quote"|emotion_codes|FLAGS
```
Flags: `DECISION`, `ORIGIN`, `CORE`, `SENSITIVE`, `PIVOT`, `GENESIS`, `TECHNICAL`
Emotion codes: `vul`, `joy`, `fear`, `trust`, `grief`, `wonder`, `rage`, `love`, `hope`, `anx`, etc.

### Palace Graph (`palace_graph.py`)
Built from ChromaDB metadata at query time — no separate graph DB. Rooms appearing in multiple wings become **tunnels** (cross-wing connections). Rooms within a wing are connected by **halls** (5 types: `hall_facts`, `hall_events`, `hall_discoveries`, `hall_preferences`, `hall_advice`). Graph is traversed BFS with a hop limit.

### Ingest Pipeline
- **`miner.py`** — project files (code, docs). Chunks by file.
- **`convo_miner.py`** — conversation exports (Claude, ChatGPT, Slack, plain text). Normalizes via `normalize.py` (5 chat formats → standard transcript), then chunks by exchange pair (one user turn + AI response = one drawer).

### MCP Server (`mcp_server.py`)
19 tools across 5 groups: palace-read, palace-write, knowledge-graph, navigation, agent-diary. The server auto-teaches AAAK and the memory protocol to the AI client on first `mempalace_status` call.

### Configuration
- `~/.mempalace/config.json` — global: `palace_path`, `collection_name`, `people_map`
- `~/.mempalace/wing_config.json` — wing definitions with keyword matchers
- `~/.mempalace/identity.txt` — Layer 0 identity text

## Key Design Invariants

- **Verbatim storage**: drawers always contain the original text, never summaries. Closets are compressed pointers, not replacements.
- **Metadata-driven routing**: wing/room/hall are stored as ChromaDB metadata fields, not derived at query time. This is what enables the +34% retrieval improvement.
- **Local-only**: no external API calls during normal operation. ChromaDB runs on disk. SQLite on disk. AAAK is pure text transformation.
- **Temporal validity**: knowledge graph facts have `valid_from`/`valid_to`. Queries without `as_of` return only current facts (`valid_to IS NULL`).
- **Exchange-pair chunking**: conversations are split so each chunk = one Q&A pair, preserving context locality.
