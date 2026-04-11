# mempalace-rs Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Implement a complete, feature-parity Rust port of MemPalace with SurrealDB + PostgreSQL/pgvector backends, AAAK compression, 4-layer memory stack, knowledge graph, palace graph, MCP server (19 tools, SSE), CLI, and docker-compose integration tests for all storage configurations.

**Architecture:** A workspace-based Rust project split into library crates (`mempalace-core`, `mempalace-surreal`, `mempalace-pg`) and a binary crate (`mempalace-rs`). All storage operations go through a `StorageBackend` trait enabling backend-swappable logic. The MCP server is an axum HTTP server emitting SSE for streaming responses; the CLI is a clap binary that wires all subsystems together.

**Tech Stack:** tokio (async), axum (HTTP/SSE), clap (CLI), surrealdb (primary store), sqlx + pgvector (PG backend), fastembed (local embeddings), serde/serde_json, thiserror/anyhow, tracing, regex, chrono, uuid, indicatif, rmcp (MCP protocol).

**Reference:** Python source lives at `~/Projects/references/baseline/mempalace/mempalace/`. Read each Python module before implementing its Rust equivalent.

---

## Phase 0 — Project Scaffold & Workspace

### Task 0.1: Workspace Cargo.toml + crate skeleton

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/mempalace-core/Cargo.toml`
- Create: `crates/mempalace-core/src/lib.rs`
- Create: `crates/mempalace-surreal/Cargo.toml`
- Create: `crates/mempalace-surreal/src/lib.rs`
- Create: `crates/mempalace-pg/Cargo.toml`
- Create: `crates/mempalace-pg/src/lib.rs`

**Step 1: Convert root Cargo.toml to workspace**

```toml
[workspace]
members = [
    "crates/mempalace-core",
    "crates/mempalace-surreal",
    "crates/mempalace-pg",
    ".",
]
resolver = "2"

[workspace.dependencies]
tokio        = { version = "1", features = ["full"] }
serde        = { version = "1", features = ["derive"] }
serde_json   = "1"
thiserror    = "2"
anyhow       = "1"
tracing      = "0.1"
uuid         = { version = "1", features = ["v4"] }
chrono       = { version = "0.4", features = ["serde"] }
regex        = "1"
async-trait  = "0.1"

[package]
name    = "mempalace-rs"
version = "0.1.0"
edition = "2024"

[[bin]]
name = "mempalace-rs"
path = "src/main.rs"

[dependencies]
mempalace-core    = { path = "crates/mempalace-core" }
mempalace-surreal = { path = "crates/mempalace-surreal", optional = true }
mempalace-pg      = { path = "crates/mempalace-pg", optional = true }
clap              = { version = "4", features = ["derive", "env"] }
anyhow.workspace  = true
tokio.workspace   = true
tracing.workspace = true
tracing-subscriber = { version = "0.3", features = ["env-filter"] }

[features]
default       = ["native", "surreal-embedded"]
native        = ["surreal-embedded"]
surreal-embedded = ["dep:mempalace-surreal", "mempalace-surreal/embedded"]
surreal-ws    = ["dep:mempalace-surreal", "mempalace-surreal/ws"]
pg            = ["dep:mempalace-pg"]
http-server   = []
integration   = []   # gates integration tests that need live Docker services
wasm          = []
```

**Step 2: Create core crate Cargo.toml**

```toml
[package]
name    = "mempalace-core"
version = "0.1.0"
edition = "2024"

[dependencies]
serde.workspace     = true
serde_json.workspace = true
thiserror.workspace = true
anyhow.workspace    = true
tracing.workspace   = true
uuid.workspace      = true
chrono.workspace    = true
regex.workspace     = true
async-trait.workspace = true
tokio.workspace     = true
```

**Step 3: mkdir all crate src dirs, create placeholder lib.rs files**

```bash
mkdir -p crates/mempalace-core/src
mkdir -p crates/mempalace-surreal/src
mkdir -p crates/mempalace-pg/src
echo "// placeholder" > crates/mempalace-core/src/lib.rs
echo "// placeholder" > crates/mempalace-surreal/src/lib.rs
echo "// placeholder" > crates/mempalace-pg/src/lib.rs
```

**Step 4: Verify workspace compiles**

```bash
cargo build
```
Expected: compiles with zero errors.

**Step 5: Commit**

```bash
git add -A
git commit -m "chore: initialize workspace with crate skeleton"
```

---

## Phase 1 — AAAK Dialect Encoder

Reference: `~/Projects/references/baseline/mempalace/mempalace/dialect.py`

The AAAK dialect is pure text processing — no DB, no async, no external deps. Implement and test fully before touching storage.

### Task 1.1: Emotion codes & flag detection

**Files:**
- Create: `crates/mempalace-core/src/dialect/mod.rs`
- Create: `crates/mempalace-core/src/dialect/emotion.rs`
- Create: `crates/mempalace-core/src/dialect/flags.rs`
- Create: `crates/mempalace-core/tests/dialect_emotion.rs`

**Step 1: Write failing test**

```rust
// crates/mempalace-core/tests/dialect_emotion.rs
use mempalace_core::dialect::emotion::{detect_emotions, encode_emotions};

#[test]
fn test_detect_decided_maps_to_determ() {
    let codes = detect_emotions("we decided to use GraphQL");
    assert!(codes.contains(&"determ".to_string()));
}

#[test]
fn test_encode_emotions_joins_with_plus() {
    let result = encode_emotions(&["vul".into(), "joy".into()]);
    assert_eq!(result, "vul+joy");
}

#[test]
fn test_encode_emotions_caps_at_three() {
    let result = encode_emotions(&["vul".into(), "joy".into(), "fear".into(), "trust".into()]);
    assert_eq!(result.split('+').count(), 3);
}
```

**Step 2: Run to verify failure**

```bash
cargo test --package mempalace-core dialect_emotion
```
Expected: FAIL — `detect_emotions` not found.

**Step 3: Implement emotion module**

```rust
// crates/mempalace-core/src/dialect/emotion.rs
use std::collections::HashMap;

pub fn emotion_signals() -> HashMap<&'static str, &'static str> {
    [
        ("decided", "determ"), ("prefer", "convict"), ("worried", "anx"),
        ("excited", "excite"), ("frustrated", "frust"), ("confused", "confuse"),
        ("love", "love"), ("hate", "rage"), ("hope", "hope"), ("fear", "fear"),
        ("trust", "trust"), ("happy", "joy"), ("sad", "grief"),
        ("surprised", "surprise"), ("grateful", "grat"), ("curious", "curious"),
        ("wonder", "wonder"), ("anxious", "anx"), ("relieved", "relief"),
        ("satisf", "satis"), ("disappoint", "grief"), ("concern", "anx"),
    ].into()
}

/// Detect emotion codes from plain text using keyword signals.
pub fn detect_emotions(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let signals = emotion_signals();
    let mut seen = std::collections::HashSet::new();
    let mut result = Vec::new();
    for (keyword, code) in &signals {
        if lower.contains(keyword) && seen.insert(*code) {
            result.push(code.to_string());
            if result.len() >= 3 { break; }
        }
    }
    result
}

/// Join up to 3 emotion codes with '+'.
pub fn encode_emotions(emotions: &[String]) -> String {
    emotions.iter().take(3).map(String::as_str).collect::<Vec<_>>().join("+")
}
```

**Step 4: Run tests**

```bash
cargo test --package mempalace-core dialect_emotion
```
Expected: all 3 PASS.

**Step 5: Write & run flag tests similarly in `dialect/flags.rs`**

Flag signals map: `("decided","DECISION"), ("chose","DECISION"), ("founded","ORIGIN"), ("core","CORE"), ("turning point","PIVOT"), ("api","TECHNICAL"), ...` — see Python `_FLAG_SIGNALS`.

```rust
// test
#[test]
fn test_decided_produces_decision_flag() {
    let flags = detect_flags("We decided to use Postgres");
    assert!(flags.contains(&"DECISION".to_string()));
}
```

**Step 6: Commit**

```bash
git add crates/mempalace-core/src/dialect/ crates/mempalace-core/tests/
git commit -m "feat(core): AAAK emotion and flag detection"
```

---

### Task 1.2: Topic extraction & key sentence

**Files:**
- Create: `crates/mempalace-core/src/dialect/topics.rs`
- Create: `crates/mempalace-core/tests/dialect_topics.rs`

**Step 1: Write failing tests**

```rust
use mempalace_core::dialect::topics::{extract_topics, extract_key_sentence};

#[test]
fn test_extract_topics_skips_stopwords() {
    let topics = extract_topics("We decided to use GraphQL instead of REST", 3);
    assert!(!topics.contains(&"the".to_string()));
    assert!(!topics.contains(&"of".to_string()));
    assert!(topics.contains(&"graphql") || topics.contains(&"rest"));
}

#[test]
fn test_extract_key_sentence_prefers_decision_words() {
    let text = "The sky is blue. We decided to migrate auth to Clerk because pricing was better.";
    let sentence = extract_key_sentence(text);
    assert!(sentence.to_lowercase().contains("decided") || sentence.to_lowercase().contains("because"));
}

#[test]
fn test_key_sentence_truncates_at_55_chars() {
    let long = "a ".repeat(100);
    let sentence = extract_key_sentence(&long);
    assert!(sentence.len() <= 58); // 55 + "..."
}
```

**Step 2: Run — expect FAIL**

```bash
cargo test --package mempalace-core dialect_topics
```

**Step 3: Implement `topics.rs`**

Stop-words list mirrors Python `_STOP_WORDS` (200+ words). Topic scoring boosts capitalized words and CamelCase. Sentence scoring boosts: `decided, because, instead, prefer, switched, chose, realized, important, key, critical, discovered, learned, conclusion, solution, reason, why, breakthrough, insight`.

**Step 4: Run — expect PASS**

```bash
cargo test --package mempalace-core dialect_topics
```

**Step 5: Commit**

```bash
git commit -am "feat(core): AAAK topic extraction and key sentence"
```

---

### Task 1.3: Dialect compress() — full pipeline

**Files:**
- Create: `crates/mempalace-core/src/dialect/compress.rs`
- Modify: `crates/mempalace-core/src/dialect/mod.rs`
- Create: `crates/mempalace-core/tests/dialect_compress.rs`

**Step 1: Write failing tests**

```rust
use mempalace_core::dialect::{Dialect, CompressMetadata};

#[test]
fn test_compress_produces_pipe_separated_line() {
    let d = Dialect::new(Default::default());
    let out = d.compress("We decided to use GraphQL over REST", None);
    assert!(out.contains('|'));
}

#[test]
fn test_compress_with_metadata_adds_header_line() {
    let d = Dialect::new(Default::default());
    let meta = CompressMetadata {
        wing: Some("wing_myapp".into()),
        room: Some("graphql".into()),
        date: Some("2026-01-15".into()),
        source_file: Some("chat_001.txt".into()),
    };
    let out = d.compress("We decided to use GraphQL over REST", Some(&meta));
    let lines: Vec<_> = out.lines().collect();
    assert_eq!(lines.len(), 2); // header + body
    assert!(lines[0].contains("wing_myapp"));
}

#[test]
fn test_compress_ratio_at_least_3x() {
    let d = Dialect::new(Default::default());
    let input = "We decided to use GraphQL instead of REST because it gives us ".repeat(20);
    let out = d.compress(&input, None);
    assert!(input.len() / out.len() >= 3);
}

#[test]
fn test_compress_includes_decision_flag_for_decided_text() {
    let d = Dialect::new(Default::default());
    let out = d.compress("We decided to switch from REST to GraphQL", None);
    assert!(out.contains("DECISION"));
}
```

**Step 2: Run — expect FAIL**

```bash
cargo test --package mempalace-core dialect_compress
```

**Step 3: Implement `Dialect` struct and `compress()`**

```rust
// src/dialect/mod.rs
pub mod emotion;
pub mod flags;
pub mod topics;
pub mod compress;

pub use compress::{Dialect, CompressMetadata, DialectConfig};
```

```rust
// src/dialect/compress.rs
use super::{emotion, flags, topics};

#[derive(Default)]
pub struct DialectConfig {
    /// name -> short code, e.g. "Alice" -> "ALC"
    pub entity_codes: std::collections::HashMap<String, String>,
    pub skip_names: Vec<String>,
}

pub struct CompressMetadata<'a> {
    pub wing: Option<&'a str>,
    pub room: Option<&'a str>,
    pub date: Option<&'a str>,
    pub source_file: Option<&'a str>,
}

pub struct Dialect {
    config: DialectConfig,
}

impl Dialect {
    pub fn new(config: DialectConfig) -> Self { Self { config } }

    pub fn compress(&self, text: &str, meta: Option<&CompressMetadata<'_>>) -> String {
        let entities = self.detect_entities(text);
        let entity_str = if entities.is_empty() { "???".into() } else { entities.join("+") };
        let topic_words = topics::extract_topics(text, 3);
        let topic_str = if topic_words.is_empty() { "misc".into() } else { topic_words.join("_") };
        let quote = topics::extract_key_sentence(text);
        let emotions = emotion::detect_emotions(text);
        let emotion_str = emotion::encode_emotions(&emotions);
        let flag_list = flags::detect_flags(text);
        let flag_str = flag_list.join("+");

        let mut lines = Vec::new();

        if let Some(m) = meta {
            if m.wing.is_some() || m.source_file.is_some() {
                let stem = m.source_file.map(|s| {
                    std::path::Path::new(s)
                        .file_stem().and_then(|s| s.to_str()).unwrap_or(s)
                }).unwrap_or("?");
                lines.push(format!(
                    "{}|{}|{}|{}",
                    m.wing.unwrap_or("?"),
                    m.room.unwrap_or("?"),
                    m.date.unwrap_or("?"),
                    stem,
                ));
            }
        }

        let mut body_parts = vec![format!("0:{entity_str}"), topic_str];
        if !quote.is_empty() { body_parts.push(format!("\"{quote}\"")); }
        if !emotion_str.is_empty() { body_parts.push(emotion_str); }
        if !flag_str.is_empty() { body_parts.push(flag_str); }
        lines.push(body_parts.join("|"));

        lines.join("\n")
    }

    fn detect_entities(&self, text: &str) -> Vec<String> {
        // check known entity_codes first, then fall back to capitalized word detection
        // mirrors Python _detect_entities_in_text()
        let mut found = Vec::new();
        for (name, code) in &self.config.entity_codes {
            if text.to_lowercase().contains(&name.to_lowercase()) {
                if !found.contains(code) { found.push(code.clone()); }
            }
        }
        if found.is_empty() {
            // detect capitalized mid-sentence words as fallback
            let re = regex::Regex::new(r"\b([A-Z][a-z]{1,})\b").unwrap();
            for cap in re.captures_iter(text).take(3) {
                let word = &cap[1];
                if word.len() >= 2 {
                    let code = word[..3.min(word.len())].to_uppercase();
                    if !found.contains(&code) { found.push(code); }
                }
            }
        }
        found.into_iter().take(3).collect()
    }

    /// Rough token estimate: 1 token ≈ 3 chars for structured text.
    pub fn token_count(text: &str) -> usize { text.len() / 3 }

    pub fn compression_ratio(original: &str, compressed: &str) -> f64 {
        Self::token_count(original) as f64 / Self::token_count(compressed).max(1) as f64
    }
}
```

**Step 4: Run — expect PASS**

```bash
cargo test --package mempalace-core dialect_compress
```

**Step 5: Run all dialect tests**

```bash
cargo test --package mempalace-core dialect
```
Expected: all PASS.

**Step 6: Commit**

```bash
git commit -am "feat(core): AAAK compress() pipeline — entities, topics, emotions, flags"
```

---

## Phase 2 — Chat Format Normalizer

Reference: `~/Projects/references/baseline/mempalace/mempalace/normalize.py` and `convo_miner.py`

### Task 2.1: Transcript normalizer (5 formats)

**Files:**
- Create: `crates/mempalace-core/src/normalize/mod.rs`
- Create: `crates/mempalace-core/src/normalize/formats.rs`
- Create: `crates/mempalace-core/tests/normalize.rs`
- Create: `crates/mempalace-core/tests/fixtures/claude_code.jsonl`
- Create: `crates/mempalace-core/tests/fixtures/chatgpt_export.json`
- Create: `crates/mempalace-core/tests/fixtures/slack_export.json`

**Step 1: Write failing tests using fixture files**

```rust
// tests/normalize.rs
use mempalace_core::normalize::normalize_content;

#[test]
fn test_plain_text_with_markers_passes_through() {
    let input = "> Hello\nHi there\n> World\nBye\n> Again\nYes";
    let output = normalize_content(input, None);
    assert_eq!(output, input);
}

#[test]
fn test_claude_code_jsonl_normalizes_to_markers() {
    let jsonl = include_str!("fixtures/claude_code.jsonl");
    let output = normalize_content(jsonl, Some("jsonl"));
    let marker_lines: Vec<_> = output.lines().filter(|l| l.starts_with('>')).collect();
    assert!(!marker_lines.is_empty(), "Should produce > markers");
}

#[test]
fn test_chatgpt_json_normalizes() {
    let json = include_str!("fixtures/chatgpt_export.json");
    let output = normalize_content(json, Some("json"));
    assert!(output.contains('>'), "Should contain > markers");
}

#[test]
fn test_slack_json_normalizes() {
    let json = include_str!("fixtures/slack_export.json");
    let output = normalize_content(json, Some("json"));
    assert!(!output.is_empty());
}
```

**Step 2: Create minimal fixture files**

`claude_code.jsonl`:
```json
{"type":"user","content":[{"type":"text","text":"What is Rust?"}]}
{"type":"assistant","content":[{"type":"text","text":"Rust is a systems language."}]}
```

`chatgpt_export.json`:
```json
[{"title":"Test","mapping":{"node1":{"message":{"author":{"role":"user"},"content":{"parts":["What is Rust?"]}},"children":["node2"]},"node2":{"message":{"author":{"role":"assistant"},"content":{"parts":["Rust is a systems language."]}}}}}]
```

**Step 3: Run — expect FAIL**

```bash
cargo test --package mempalace-core normalize
```

**Step 4: Implement normalizer**

`normalize_content(text, hint) -> String` — tries each format detector in order:
1. Check for `>` markers (≥3 lines) → passthrough
2. If hint == "jsonl" or first non-whitespace chars are `{` on multiple lines → try Claude Code JSONL
3. Try ChatGPT conversations.json schema (array with `mapping` key)
4. Try Claude.ai export schema (`conversations` array)
5. Try Slack export schema (array of objects with `user` + `text` fields)
6. Fallback: return unchanged

**Step 5: Run — expect PASS**

```bash
cargo test --package mempalace-core normalize
```

**Step 6: Commit**

```bash
git commit -am "feat(core): chat format normalizer — 5 formats"
```

---

### Task 2.2: Exchange-pair chunker

**Files:**
- Create: `crates/mempalace-core/src/normalize/chunker.rs`
- Create: `crates/mempalace-core/tests/chunker.rs`

**Step 1: Write failing tests**

```rust
use mempalace_core::normalize::chunker::chunk_exchanges;

#[test]
fn test_chunks_by_exchange_pair() {
    let transcript = "> What is Rust?\nRust is a systems language.\n> Why use it?\nMemory safety.";
    let chunks = chunk_exchanges(transcript);
    assert_eq!(chunks.len(), 2);
    assert!(chunks[0].contains("> What is Rust?"));
    assert!(chunks[0].contains("Rust is a systems language."));
}

#[test]
fn test_falls_back_to_paragraph_chunks_without_markers() {
    let text = "First paragraph.\n\nSecond paragraph.\n\nThird paragraph.";
    let chunks = chunk_exchanges(text);
    assert_eq!(chunks.len(), 3);
}

#[test]
fn test_min_chunk_size_filters_tiny_chunks() {
    let text = "> Hi\nHi\n> Ok\nOk\n> Actual content here with substance\nYes this is real content.";
    let chunks = chunk_exchanges(text);
    // tiny "Hi/Ok" exchanges below MIN_CHUNK_SIZE=30 chars should be filtered
    for chunk in &chunks {
        assert!(chunk.len() >= 30 || chunks.len() == 1);
    }
}
```

**Step 2: Run — expect FAIL**

```bash
cargo test --package mempalace-core chunker
```

**Step 3: Implement chunker**

Mirrors Python `chunk_exchanges()`: count `>` lines, if ≥3 use `_chunk_by_exchange`, else `_chunk_by_paragraph`. `MIN_CHUNK_SIZE = 30`.

**Step 4: Run — expect PASS**

**Step 5: Commit**

```bash
git commit -am "feat(core): exchange-pair chunker"
```

---

## Phase 3 — Config & Storage Abstraction

### Task 3.1: Config types

**Files:**
- Create: `crates/mempalace-core/src/config.rs`
- Create: `crates/mempalace-core/tests/config.rs`

**Step 1: Write failing tests**

```rust
use mempalace_core::config::MempalaceConfig;

#[test]
fn test_default_palace_path_is_under_home() {
    let cfg = MempalaceConfig::default();
    assert!(cfg.palace_path.to_string_lossy().contains(".mempalace"));
}

#[test]
fn test_from_json_roundtrip() {
    let json = r#"{"palace_path":"/tmp/palace","collection_name":"test","people_map":{"Alice":"ALC"},"reranker":"passthrough"}"#;
    let cfg: MempalaceConfig = serde_json::from_str(json).unwrap();
    assert_eq!(cfg.collection_name, "test");
    assert_eq!(cfg.people_map.get("Alice").map(String::as_str), Some("ALC"));
}
```

**Step 2: Run — expect FAIL**

```bash
cargo test --package mempalace-core config
```

**Step 3: Implement config**

```rust
// src/config.rs
use std::path::PathBuf;
use std::collections::HashMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MempalaceConfig {
    #[serde(default = "default_palace_path")]
    pub palace_path: PathBuf,
    #[serde(default = "default_collection_name")]
    pub collection_name: String,
    #[serde(default)]
    pub people_map: HashMap<String, String>,
    #[serde(default = "default_reranker")]
    pub reranker: RerankerKind,
    pub reranker_endpoint: Option<String>,
    pub reranker_model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum RerankerKind { #[default] Passthrough, Rrf, CrossEncoder, Llm }

fn default_palace_path() -> PathBuf {
    dirs::home_dir().unwrap_or_default().join(".mempalace").join("palace")
}
fn default_collection_name() -> String { "mempalace_drawers".into() }
fn default_reranker() -> RerankerKind { RerankerKind::Passthrough }

impl Default for MempalaceConfig {
    fn default() -> Self {
        Self {
            palace_path: default_palace_path(),
            collection_name: default_collection_name(),
            people_map: HashMap::new(),
            reranker: RerankerKind::Passthrough,
            reranker_endpoint: None,
            reranker_model: None,
        }
    }
}

impl MempalaceConfig {
    pub fn load() -> anyhow::Result<Self> {
        let path = dirs::home_dir()
            .unwrap_or_default()
            .join(".mempalace")
            .join("config.json");
        if path.exists() {
            let s = std::fs::read_to_string(&path)?;
            Ok(serde_json::from_str(&s)?)
        } else {
            Ok(Self::default())
        }
    }
}
```

Add `dirs = "5"` to core crate dependencies.

**Step 4: Run — expect PASS**

**Step 5: Commit**

```bash
git commit -am "feat(core): config types with serde roundtrip"
```

---

### Task 3.2: StorageBackend trait

**Files:**
- Create: `crates/mempalace-core/src/storage/mod.rs`
- Create: `crates/mempalace-core/src/storage/types.rs`
- Create: `crates/mempalace-core/tests/storage_trait.rs`

**Step 1: Define types**

```rust
// src/storage/types.rs
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Drawer {
    pub id: String,
    pub content: String,
    pub wing: String,
    pub room: String,
    pub hall: String,
    pub source_file: Option<String>,
    pub date: Option<String>,
    pub importance: f32,
    pub embedding: Option<Vec<f32>>,
}

#[derive(Debug, Clone, Default)]
pub struct DrawerFilter {
    pub wing: Option<String>,
    pub room: Option<String>,
    pub hall: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DrawerHit {
    pub drawer: Drawer,
    pub similarity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WingStats { pub name: String, pub count: usize }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomStats { pub name: String, pub wing: String, pub count: usize }
```

**Step 2: Define the trait**

```rust
// src/storage/mod.rs
pub mod types;
use types::*;
use async_trait::async_trait;

#[async_trait]
pub trait StorageBackend: Send + Sync {
    // ── Drawers (write) ──────────────────────────────────────────────────
    async fn add_drawer(&self, drawer: Drawer) -> anyhow::Result<String>;
    async fn delete_drawer(&self, id: &str) -> anyhow::Result<()>;

    // ── Drawers (read) ───────────────────────────────────────────────────
    async fn get_drawer(&self, id: &str) -> anyhow::Result<Option<Drawer>>;
    async fn list_drawers(&self, filter: DrawerFilter, limit: usize) -> anyhow::Result<Vec<Drawer>>;
    async fn search_drawers(
        &self, query_embedding: &[f32], filter: DrawerFilter, n: usize,
    ) -> anyhow::Result<Vec<DrawerHit>>;
    async fn check_duplicate(&self, content_hash: &str) -> anyhow::Result<bool>;

    // ── Taxonomy ─────────────────────────────────────────────────────────
    async fn list_wings(&self) -> anyhow::Result<Vec<WingStats>>;
    async fn list_rooms(&self, wing: Option<&str>) -> anyhow::Result<Vec<RoomStats>>;
    async fn drawer_count(&self) -> anyhow::Result<usize>;
}
```

**Step 3: Write trait object test with a mock**

```rust
// tests/storage_trait.rs
use mempalace_core::storage::{StorageBackend, types::*};
use async_trait::async_trait;

struct MockStorage;

#[async_trait]
impl StorageBackend for MockStorage {
    async fn add_drawer(&self, drawer: Drawer) -> anyhow::Result<String> {
        Ok(drawer.id.clone())
    }
    async fn delete_drawer(&self, _id: &str) -> anyhow::Result<()> { Ok(()) }
    async fn get_drawer(&self, _id: &str) -> anyhow::Result<Option<Drawer>> { Ok(None) }
    async fn list_drawers(&self, _f: DrawerFilter, _l: usize) -> anyhow::Result<Vec<Drawer>> { Ok(vec![]) }
    async fn search_drawers(&self, _emb: &[f32], _f: DrawerFilter, _n: usize) -> anyhow::Result<Vec<DrawerHit>> { Ok(vec![]) }
    async fn check_duplicate(&self, _h: &str) -> anyhow::Result<bool> { Ok(false) }
    async fn list_wings(&self) -> anyhow::Result<Vec<WingStats>> { Ok(vec![]) }
    async fn list_rooms(&self, _w: Option<&str>) -> anyhow::Result<Vec<RoomStats>> { Ok(vec![]) }
    async fn drawer_count(&self) -> anyhow::Result<usize> { Ok(0) }
}

#[tokio::test]
async fn test_mock_backend_satisfies_trait() {
    let store: Box<dyn StorageBackend> = Box::new(MockStorage);
    assert_eq!(store.drawer_count().await.unwrap(), 0);
    assert!(!store.check_duplicate("abc").await.unwrap());
}
```

**Step 4: Run — expect PASS**

```bash
cargo test --package mempalace-core storage_trait
```

**Step 5: Commit**

```bash
git commit -am "feat(core): StorageBackend trait + types"
```

---

### Task 3.3: Embedder abstraction

**Files:**
- Create: `crates/mempalace-core/src/embedder.rs`
- Create: `crates/mempalace-core/tests/embedder.rs`

**Step 1: Write tests**

```rust
use mempalace_core::embedder::{Embedder, FastEmbedder};

#[tokio::test]
async fn test_embed_returns_correct_dimension() {
    let embedder = FastEmbedder::new_default().await.unwrap();
    let vec = embedder.embed("hello world").await.unwrap();
    assert_eq!(vec.len(), 384); // all-MiniLM-L6-v2 produces 384 dims
}

#[tokio::test]
async fn test_similar_texts_have_higher_similarity() {
    let embedder = FastEmbedder::new_default().await.unwrap();
    let a = embedder.embed("auth migration to Clerk").await.unwrap();
    let b = embedder.embed("switching authentication to Clerk").await.unwrap();
    let c = embedder.embed("bake chocolate cake").await.unwrap();
    let sim_ab = cosine_similarity(&a, &b);
    let sim_ac = cosine_similarity(&a, &c);
    assert!(sim_ab > sim_ac, "Similar auth texts should score higher than unrelated text");
}

fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let mag_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let mag_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    dot / (mag_a * mag_b)
}
```

Add `fastembed = "4"` to core dependencies.

**Step 2: Implement `Embedder` trait and `FastEmbedder`**

```rust
// src/embedder.rs
use async_trait::async_trait;

#[async_trait]
pub trait Embedder: Send + Sync {
    async fn embed(&self, text: &str) -> anyhow::Result<Vec<f32>>;
    async fn embed_batch(&self, texts: &[&str]) -> anyhow::Result<Vec<Vec<f32>>>;
    fn dimension(&self) -> usize;
}

pub struct FastEmbedder { inner: fastembed::TextEmbedding }

impl FastEmbedder {
    pub async fn new_default() -> anyhow::Result<Self> {
        let model = fastembed::TextEmbedding::try_new(Default::default())?;
        Ok(Self { inner: model })
    }
}

#[async_trait]
impl Embedder for FastEmbedder {
    async fn embed(&self, text: &str) -> anyhow::Result<Vec<f32>> {
        let mut results = self.embed_batch(&[text]).await?;
        results.pop().ok_or_else(|| anyhow::anyhow!("empty embedding result"))
    }
    async fn embed_batch(&self, texts: &[&str]) -> anyhow::Result<Vec<Vec<f32>>> {
        let owned: Vec<String> = texts.iter().map(|s| s.to_string()).collect();
        let results = self.inner.embed(owned, None)?;
        Ok(results)
    }
    fn dimension(&self) -> usize { 384 }
}
```

**Step 3: Run — expect PASS**

```bash
cargo test --package mempalace-core embedder -- --nocapture
```
Note: first run downloads the model (~25MB). Subsequent runs use cache.

**Step 4: Commit**

```bash
git commit -am "feat(core): Embedder trait + FastEmbedder (all-MiniLM-L6-v2)"
```

---

## Phase 4 — SurrealDB Storage Driver

### Task 4.1: SurrealDB crate setup + schema migration

**Files:**
- Create: `crates/mempalace-surreal/Cargo.toml` (full)
- Create: `crates/mempalace-surreal/src/lib.rs`
- Create: `crates/mempalace-surreal/src/backend.rs`
- Create: `crates/mempalace-surreal/src/schema.rs`
- Create: `crates/mempalace-surreal/tests/surreal_backend.rs`

**Step 1: Fill out Cargo.toml**

```toml
[package]
name    = "mempalace-surreal"
version = "0.1.0"
edition = "2024"

[features]
embedded = ["surrealdb/kv-rocksdb"]
ws       = ["surrealdb/protocol-ws"]

[dependencies]
mempalace-core = { path = "../mempalace-core" }
surrealdb      = { version = "2", default-features = false }
tokio.workspace = true
serde.workspace = true
serde_json.workspace = true
thiserror.workspace = true
anyhow.workspace    = true
tracing.workspace   = true
async-trait.workspace = true
```

**Step 2: Write failing integration test (unit mode uses in-memory SurrealDB)**

```rust
// tests/surreal_backend.rs
// These tests run against in-memory SurrealDB — no Docker needed.
use mempalace_surreal::SurrealBackend;
use mempalace_core::storage::{StorageBackend, types::*};

async fn make_backend() -> SurrealBackend {
    SurrealBackend::connect_memory("mempalace", "palace").await.unwrap()
}

#[tokio::test]
async fn test_add_and_count_drawer() {
    let store = make_backend().await;
    let drawer = Drawer {
        id: "d1".into(), content: "auth migration to Clerk".into(),
        wing: "wing_myapp".into(), room: "auth-migration".into(),
        hall: "hall_facts".into(), source_file: None, date: None,
        importance: 3.0, embedding: None,
    };
    store.add_drawer(drawer).await.unwrap();
    assert_eq!(store.drawer_count().await.unwrap(), 1);
}

#[tokio::test]
async fn test_list_wings_reflects_added_drawers() {
    let store = make_backend().await;
    for i in 0..3 {
        let d = Drawer { id: format!("d{i}"), content: "test".into(),
            wing: "wing_myapp".into(), room: "general".into(),
            hall: "hall_facts".into(), source_file: None, date: None,
            importance: 1.0, embedding: None };
        store.add_drawer(d).await.unwrap();
    }
    let wings = store.list_wings().await.unwrap();
    assert_eq!(wings.len(), 1);
    assert_eq!(wings[0].name, "wing_myapp");
    assert_eq!(wings[0].count, 3);
}

#[tokio::test]
async fn test_delete_drawer_removes_it() {
    let store = make_backend().await;
    let d = Drawer { id: "del1".into(), content: "x".into(),
        wing: "w".into(), room: "r".into(), hall: "h".into(),
        source_file: None, date: None, importance: 1.0, embedding: None };
    store.add_drawer(d).await.unwrap();
    store.delete_drawer("del1").await.unwrap();
    assert_eq!(store.drawer_count().await.unwrap(), 0);
}
```

**Step 3: Run — expect FAIL (not implemented)**

```bash
cargo test --package mempalace-surreal surreal_backend
```

**Step 4: Implement `SurrealBackend`**

`connect_memory(ns, db)` → `Surreal::new::<Mem>(())`. `connect_ws(url, ns, db)` → `Surreal::new::<Ws>(url)`.

Schema in `schema.rs`: `DEFINE TABLE drawers SCHEMAFULL; DEFINE FIELD content ON TABLE drawers TYPE string; DEFINE FIELD wing ON TABLE drawers TYPE string; ...` Run at connect time.

**Step 5: Implement vector search**

SurrealDB 2.x supports HNSW vector indexes:

```sql
DEFINE INDEX drawer_embedding ON TABLE drawers FIELDS embedding HNSW DIMENSION 384 DIST COSINE;
```

Search query:
```sql
SELECT *, vector::similarity::cosine(embedding, $query) AS score
FROM drawers
WHERE wing = $wing
ORDER BY score DESC
LIMIT $n
```

**Step 6: Run — expect PASS**

```bash
cargo test --package mempalace-surreal surreal_backend
```

**Step 7: Commit**

```bash
git commit -am "feat(surreal): SurrealDB storage backend with HNSW vector search"
```

---

### Task 4.2: SurrealDB server-mode integration test (requires Docker)

**Files:**
- Create: `docker-compose.test.yml`
- Create: `crates/mempalace-surreal/tests/surreal_server_integration.rs`

**Step 1: Create `docker-compose.test.yml`**

```yaml
# Integration test compose — spin up with: docker compose -f docker-compose.test.yml up -d
services:
  surrealdb-test:
    image: surrealdb/surrealdb:latest
    command:
      - start
      - --log=warn
      - --user=root
      - --pass=root
      - --bind=0.0.0.0:8001
      - memory    # ephemeral — test isolation
    ports:
      - "8001:8001"
    healthcheck:
      test: ["CMD", "/surreal", "isready", "--conn", "http://localhost:8001"]
      interval: 5s
      timeout: 3s
      retries: 10

  postgres-test:
    image: pgvector/pgvector:pg17
    environment:
      POSTGRES_USER: mempalace
      POSTGRES_PASSWORD: mempalace
      POSTGRES_DB: mempalace_test
    ports:
      - "5433:5432"
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U mempalace -d mempalace_test"]
      interval: 5s
      timeout: 3s
      retries: 10
```

**Step 2: Write server-mode integration test**

```rust
// tests/surreal_server_integration.rs
// Gated behind `integration` feature — only runs when Docker services are up.
#![cfg(feature = "integration")]

use mempalace_surreal::SurrealBackend;
use mempalace_core::storage::{StorageBackend, types::*};

const SURREAL_URL: &str = "ws://localhost:8001/rpc";

#[tokio::test]
async fn test_server_mode_add_and_search() {
    let store = SurrealBackend::connect_ws(SURREAL_URL, "mempalace", "palace")
        .await
        .expect("SurrealDB server must be running on :8001 (docker compose -f docker-compose.test.yml up -d)");

    let embedding = vec![0.1f32; 384];
    let drawer = Drawer {
        id: uuid::Uuid::new_v4().to_string(),
        content: "auth migration to Clerk — decided because of pricing".into(),
        wing: "wing_test".into(),
        room: "auth-migration".into(),
        hall: "hall_facts".into(),
        source_file: None,
        date: None,
        importance: 4.0,
        embedding: Some(embedding.clone()),
    };
    store.add_drawer(drawer).await.unwrap();

    let hits = store.search_drawers(&embedding, Default::default(), 1).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].similarity > 0.9);
}
```

**Step 3: Add integration test runner script**

Create `scripts/integration-test.sh`:

```bash
#!/usr/bin/env bash
set -euo pipefail

echo "==> Starting test services..."
docker compose -f docker-compose.test.yml up -d --wait

echo "==> Running integration tests (SurrealDB)..."
SURREAL_URL=ws://localhost:8001/rpc \
  DATABASE_URL=postgres://mempalace:mempalace@localhost:5433/mempalace_test \
  cargo test --features integration -- --nocapture

echo "==> Tearing down test services..."
docker compose -f docker-compose.test.yml down -v

echo "==> Integration tests PASSED"
```

```bash
chmod +x scripts/integration-test.sh
```

**Step 4: Run unit tests only (no Docker)**

```bash
cargo test --package mempalace-surreal
```
Expected: PASS (skips integration tests, they are `#[cfg(feature = "integration")]`).

**Step 5: Run integration tests (requires Docker)**

```bash
./scripts/integration-test.sh
```
Expected: PASS.

**Step 6: Commit**

```bash
git commit -am "feat(surreal): server-mode integration test + docker-compose.test.yml"
```

---

## Phase 5 — PostgreSQL / pgvector Driver

### Task 5.1: PG backend implementation

**Files:**
- Create: `crates/mempalace-pg/Cargo.toml` (full)
- Create: `crates/mempalace-pg/src/backend.rs`
- Create: `crates/mempalace-pg/tests/pg_unit.rs`
- Create: `crates/mempalace-pg/tests/pg_integration.rs`

**Step 1: Cargo.toml**

```toml
[package]
name    = "mempalace-pg"
version = "0.1.0"
edition = "2024"

[dependencies]
mempalace-core = { path = "../mempalace-core" }
sqlx           = { version = "0.8", features = ["postgres", "runtime-tokio", "macros", "uuid", "chrono"] }
pgvector       = { version = "0.4", features = ["sqlx"] }
tokio.workspace = true
serde.workspace = true
thiserror.workspace = true
anyhow.workspace    = true
async-trait.workspace = true
```

**Step 2: Write failing unit test (uses `sqlx::test` with embedded PG via `testcontainers` or mocked)**

For unit tests without Docker, test only the SQL query construction logic. Full integration tests require live PG.

```rust
// tests/pg_unit.rs
use mempalace_pg::PgBackend;

#[test]
fn test_build_search_query_with_wing_filter() {
    let sql = PgBackend::build_search_sql(Some("wing_myapp"), None, 5);
    assert!(sql.contains("wing = $2"));
    assert!(sql.contains("ORDER BY score DESC"));
    assert!(sql.contains("LIMIT 5"));
}

#[test]
fn test_build_search_query_no_filter() {
    let sql = PgBackend::build_search_sql(None, None, 10);
    assert!(!sql.contains("WHERE wing"));
    assert!(sql.contains("LIMIT 10"));
}
```

**Step 3: Implement `PgBackend`**

```rust
// src/backend.rs
impl PgBackend {
    /// Build the vector similarity SQL, injecting optional filter conditions.
    /// Uses pgvector's `<=>` cosine distance operator.
    pub fn build_search_sql(wing: Option<&str>, room: Option<&str>, n: usize) -> String {
        let mut conditions = vec!["1=1".to_string()];
        if wing.is_some()  { conditions.push("wing = $2".into()); }
        if room.is_some()  { conditions.push("room = $3".into()); }
        format!(
            "SELECT *, 1 - (embedding <=> $1) AS score \
             FROM drawers \
             WHERE {} \
             ORDER BY score DESC \
             LIMIT {n}",
            conditions.join(" AND ")
        )
    }

    pub async fn connect(database_url: &str) -> anyhow::Result<Self> {
        let pool = sqlx::PgPool::connect(database_url).await?;
        let backend = Self { pool };
        backend.run_migrations().await?;
        Ok(backend)
    }

    async fn run_migrations(&self) -> anyhow::Result<()> {
        // Runs docker/postgres/init.sql equivalent via sqlx::migrate! or raw SQL
        sqlx::query("CREATE EXTENSION IF NOT EXISTS vector").execute(&self.pool).await?;
        // ... rest of schema creation
        Ok(())
    }
}
```

**Step 4: Write PG integration test (gated `#[cfg(feature = "integration")]`)**

```rust
// tests/pg_integration.rs
#![cfg(feature = "integration")]

use mempalace_pg::PgBackend;
use mempalace_core::storage::{StorageBackend, types::*};

const PG_URL: &str = "postgres://mempalace:mempalace@localhost:5433/mempalace_test";

#[tokio::test]
async fn test_pg_add_and_vector_search() {
    let store = PgBackend::connect(PG_URL).await
        .expect("Postgres must be running on :5433 (docker compose -f docker-compose.test.yml up -d)");

    let embedding: Vec<f32> = (0..384).map(|i| (i as f32) / 384.0).collect();
    let drawer = Drawer {
        id: uuid::Uuid::new_v4().to_string(),
        content: "decided to use pgvector for embeddings".into(),
        wing: "wing_pg_test".into(),
        room: "database".into(),
        hall: "hall_facts".into(),
        source_file: None, date: None,
        importance: 3.0,
        embedding: Some(embedding.clone()),
    };
    store.add_drawer(drawer).await.unwrap();

    let hits = store.search_drawers(&embedding, Default::default(), 1).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].similarity > 0.99);
}
```

**Step 5: Run unit tests**

```bash
cargo test --package mempalace-pg pg_unit
```
Expected: PASS.

**Step 6: Run full integration suite (both backends)**

```bash
./scripts/integration-test.sh
```
Expected: SurrealDB + PostgreSQL integration tests both PASS.

**Step 7: Commit**

```bash
git commit -am "feat(pg): PostgreSQL/pgvector storage backend"
```

---

## Phase 6 — Knowledge Graph

Reference: `~/Projects/references/baseline/mempalace/mempalace/knowledge_graph.py`

### Task 6.1: Temporal entity-relationship graph

**Files:**
- Create: `crates/mempalace-core/src/knowledge_graph/mod.rs`
- Create: `crates/mempalace-core/src/knowledge_graph/types.rs`
- Create: `crates/mempalace-core/tests/knowledge_graph.rs`

The KG uses SurrealDB graph relations (or falls back to SQLite via `rusqlite` for the embedded case). Implement with SurrealDB as primary and expose through `KnowledgeGraph` struct that accepts a `StorageBackend` reference.

**Step 1: Write failing tests**

```rust
use mempalace_core::knowledge_graph::KnowledgeGraph;
use mempalace_surreal::SurrealBackend;

async fn make_kg() -> KnowledgeGraph {
    let store = SurrealBackend::connect_memory("mempalace", "palace").await.unwrap();
    KnowledgeGraph::new(std::sync::Arc::new(store))
}

#[tokio::test]
async fn test_add_triple_and_query_entity() {
    let kg = make_kg().await;
    kg.add_triple("Kai", "works_on", "Orion", Some("2025-06-01"), None, 1.0, None, None).await.unwrap();

    let facts = kg.query_entity("Kai", None, "outgoing").await.unwrap();
    assert_eq!(facts.len(), 1);
    assert_eq!(facts[0].predicate, "works_on");
    assert_eq!(facts[0].object, "Orion");
    assert!(facts[0].current);
}

#[tokio::test]
async fn test_invalidate_removes_from_current_facts() {
    let kg = make_kg().await;
    kg.add_triple("Maya", "assigned_to", "auth-migration", Some("2026-01-15"), None, 1.0, None, None).await.unwrap();
    kg.invalidate("Maya", "assigned_to", "auth-migration", Some("2026-02-01")).await.unwrap();

    let current = kg.query_entity("Maya", None, "outgoing").await.unwrap();
    assert!(current.iter().all(|f| !f.current));
}

#[tokio::test]
async fn test_temporal_query_as_of_date() {
    let kg = make_kg().await;
    kg.add_triple("Kai", "works_on", "Orion", Some("2025-06-01"), Some("2026-03-01"), 1.0, None, None).await.unwrap();

    // Before end date — should appear
    let jan = kg.query_entity("Kai", Some("2026-01-20"), "outgoing").await.unwrap();
    assert!(!jan.is_empty());

    // After end date — should not appear
    let may = kg.query_entity("Kai", Some("2026-05-01"), "outgoing").await.unwrap();
    assert!(may.is_empty() || may.iter().all(|f| !f.current));
}

#[tokio::test]
async fn test_timeline_is_chronological() {
    let kg = make_kg().await;
    kg.add_triple("Alice", "started", "project-a", Some("2025-01-01"), None, 1.0, None, None).await.unwrap();
    kg.add_triple("Alice", "completed", "project-a", Some("2025-06-01"), None, 1.0, None, None).await.unwrap();

    let timeline = kg.timeline(Some("Alice")).await.unwrap();
    assert_eq!(timeline.len(), 2);
    assert_eq!(timeline[0].predicate, "started");
    assert_eq!(timeline[1].predicate, "completed");
}

#[tokio::test]
async fn test_stats_reflect_entity_and_triple_counts() {
    let kg = make_kg().await;
    kg.add_triple("Bob", "knows", "Alice", None, None, 1.0, None, None).await.unwrap();
    let stats = kg.stats().await.unwrap();
    assert!(stats.entities >= 2);
    assert!(stats.triples >= 1);
}
```

**Step 2: Run — expect FAIL**

```bash
cargo test --package mempalace-core knowledge_graph
```

**Step 3: Implement `KnowledgeGraph`**

- `add_entity(name, type, props)` → upsert into `entities` table
- `add_triple(subject, predicate, object, valid_from, valid_to, confidence, source_closet, source_file)` → idempotent (check existing with same s/p/o and null valid_to)
- `invalidate(subject, predicate, object, ended)` → UPDATE valid_to
- `query_entity(name, as_of, direction)` → JOIN entities, filter by date window
- `timeline(entity)` → ORDER BY valid_from ASC
- `stats()` → counts + distinct predicates

**Step 4: Run — expect PASS**

```bash
cargo test --package mempalace-core knowledge_graph
```

**Step 5: Add KG integration test (Docker)**

```rust
// in crates/mempalace-surreal/tests/kg_integration.rs
#![cfg(feature = "integration")]
// Same tests as above but against live SurrealDB server on :8001
```

**Step 6: Commit**

```bash
git commit -am "feat(core): temporal knowledge graph — add/query/invalidate/timeline"
```

---

## Phase 7 — Palace Graph

Reference: `~/Projects/references/baseline/mempalace/mempalace/palace_graph.py`

### Task 7.1: Graph traversal — build, traverse, find_tunnels

**Files:**
- Create: `crates/mempalace-core/src/palace_graph.rs`
- Create: `crates/mempalace-core/tests/palace_graph.rs`

**Step 1: Write failing tests**

```rust
use mempalace_core::palace_graph::{PalaceGraph, GraphStats};
use mempalace_surreal::SurrealBackend;
use mempalace_core::storage::{StorageBackend, types::*};

async fn populated_backend() -> std::sync::Arc<dyn StorageBackend> {
    let store = SurrealBackend::connect_memory("mempalace", "palace").await.unwrap();
    // Add drawers: same room "auth-migration" in two different wings
    for (wing, id) in [("wing_kai", "d1"), ("wing_driftwood", "d2"), ("wing_priya", "d3")] {
        let d = Drawer { id: id.into(), content: format!("auth content for {wing}"),
            wing: wing.into(), room: "auth-migration".into(),
            hall: "hall_facts".into(), source_file: None, date: None, importance: 3.0, embedding: None };
        store.add_drawer(d).await.unwrap();
    }
    std::sync::Arc::new(store)
}

#[tokio::test]
async fn test_tunnel_found_for_shared_room() {
    let backend = populated_backend().await;
    let graph = PalaceGraph::build(&*backend).await.unwrap();
    let tunnels = graph.find_tunnels(None, None);
    assert!(!tunnels.is_empty());
    let auth_tunnel = tunnels.iter().find(|t| t.room == "auth-migration");
    assert!(auth_tunnel.is_some());
    let t = auth_tunnel.unwrap();
    assert!(t.wings.len() >= 2);
}

#[tokio::test]
async fn test_traverse_bfs_finds_connected_rooms() {
    let backend = populated_backend().await;
    let graph = PalaceGraph::build(&*backend).await.unwrap();
    let results = graph.traverse("auth-migration", 2);
    assert!(!results.is_empty());
    assert_eq!(results[0].room, "auth-migration");
    assert_eq!(results[0].hop, 0);
}

#[tokio::test]
async fn test_graph_stats_counts_tunnel_rooms() {
    let backend = populated_backend().await;
    let graph = PalaceGraph::build(&*backend).await.unwrap();
    let stats = graph.stats();
    assert!(stats.tunnel_rooms >= 1);
}

#[tokio::test]
async fn test_find_tunnels_between_specific_wings() {
    let backend = populated_backend().await;
    let graph = PalaceGraph::build(&*backend).await.unwrap();
    let tunnels = graph.find_tunnels(Some("wing_kai"), Some("wing_driftwood"));
    assert!(!tunnels.is_empty());
    assert!(tunnels.iter().all(|t| t.wings.contains(&"wing_kai".to_string()) && t.wings.contains(&"wing_driftwood".to_string())));
}
```

**Step 2: Run — expect FAIL**

**Step 3: Implement `PalaceGraph`**

`build()`: loads all drawer metadata, groups by room, collects wings/halls per room.
`find_tunnels(wing_a, wing_b)`: rooms with ≥2 wings, optionally filtered.
`traverse(start_room, max_hops)`: BFS — from start, hop to rooms sharing a wing, up to `max_hops`.
`stats()`: totals.

**Step 4: Run — expect PASS**

```bash
cargo test --package mempalace-core palace_graph
```

**Step 5: Commit**

```bash
git commit -am "feat(core): palace graph — build, traverse, tunnels, stats"
```

---

## Phase 8 — 4-Layer Memory Stack

Reference: `~/Projects/references/baseline/mempalace/mempalace/layers.py`

### Task 8.1: All four layers

**Files:**
- Create: `crates/mempalace-core/src/layers/mod.rs`
- Create: `crates/mempalace-core/src/layers/layer0.rs`
- Create: `crates/mempalace-core/src/layers/layer1.rs`
- Create: `crates/mempalace-core/src/layers/layer2.rs`
- Create: `crates/mempalace-core/src/layers/layer3.rs`
- Create: `crates/mempalace-core/src/layers/stack.rs`
- Create: `crates/mempalace-core/tests/layers.rs`

**Step 1: Write failing tests**

```rust
use mempalace_core::layers::{MemoryStack, StackStatus};
use mempalace_surreal::SurrealBackend;
use mempalace_core::storage::types::*;
use std::sync::Arc;

async fn make_stack_with_drawers() -> MemoryStack {
    let backend = Arc::new(SurrealBackend::connect_memory("mp", "p").await.unwrap());
    for i in 0..5 {
        let d = Drawer { id: format!("d{i}"), content: format!("memory entry {i} about auth"),
            wing: "wing_myapp".into(), room: "auth".into(), hall: "hall_facts".into(),
            source_file: None, date: None, importance: (i as f32) + 1.0, embedding: None };
        backend.add_drawer(d).await.unwrap();
    }
    let embedder = Arc::new(mempalace_core::embedder::FastEmbedder::new_default().await.unwrap());
    MemoryStack::new(backend, embedder, None)
}

#[tokio::test]
async fn test_wake_up_contains_l0_and_l1_sections() {
    let stack = make_stack_with_drawers().await;
    let text = stack.wake_up(None).await.unwrap();
    assert!(text.contains("L1"), "Should contain L1 section header");
}

#[tokio::test]
async fn test_wake_up_token_estimate_under_1000() {
    let stack = make_stack_with_drawers().await;
    let text = stack.wake_up(None).await.unwrap();
    let tokens = text.len() / 4;
    assert!(tokens < 1000, "Wake-up should be < 1000 tokens, got {tokens}");
}

#[tokio::test]
async fn test_recall_l2_filters_by_wing() {
    let stack = make_stack_with_drawers().await;
    let text = stack.recall(Some("wing_myapp"), None, 10).await.unwrap();
    assert!(text.contains("L2"));
    assert!(text.contains("auth"));
}

#[tokio::test]
async fn test_search_l3_returns_results() {
    let stack = make_stack_with_drawers().await;
    let text = stack.search("auth migration", None, None, 3).await.unwrap();
    assert!(text.contains("L3") || text.contains("auth"));
}

#[tokio::test]
async fn test_status_reports_drawer_count() {
    let stack = make_stack_with_drawers().await;
    let status = stack.status().await.unwrap();
    assert_eq!(status.total_drawers, 5);
}
```

**Step 2: Implement each layer**

- **Layer0**: reads `~/.mempalace/identity.txt`, returns default if missing. Pure sync.
- **Layer1**: async — queries backend for drawers sorted by `importance` DESC, groups by room, caps at `MAX_DRAWERS=15` and `MAX_CHARS=3200`. Produces `## L1 — ESSENTIAL STORY` block.
- **Layer2**: async — filtered get from backend by wing/room. Produces `## L2 — ON-DEMAND` block.
- **Layer3**: async — `embed(query)` then `search_drawers()`. Produces `## L3 — SEARCH RESULTS` block.
- **MemoryStack**: holds `Arc<dyn StorageBackend>` + `Arc<dyn Embedder>`. `wake_up()` = L0 + L1.

**Step 3: Run — expect PASS**

```bash
cargo test --package mempalace-core layers
```

**Step 4: Commit**

```bash
git commit -am "feat(core): 4-layer memory stack (L0/L1/L2/L3 + MemoryStack)"
```

---

## Phase 9 — Ingest Pipeline

Reference: `~/Projects/references/baseline/mempalace/mempalace/miner.py` and `convo_miner.py`

### Task 9.1: Project file miner

**Files:**
- Create: `crates/mempalace-core/src/ingest/mod.rs`
- Create: `crates/mempalace-core/src/ingest/miner.rs`
- Create: `crates/mempalace-core/tests/miner.rs`

**Step 1: Write failing tests using temp directories**

```rust
use mempalace_core::ingest::miner::mine_directory;
use mempalace_surreal::SurrealBackend;
use std::sync::Arc;
use tempfile::TempDir;

#[tokio::test]
async fn test_mine_produces_drawers_for_text_files() {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("notes.md"), "We decided to use GraphQL because REST was too verbose.").unwrap();

    let backend = Arc::new(SurrealBackend::connect_memory("mp", "p").await.unwrap());
    let embedder = Arc::new(mempalace_core::embedder::FastEmbedder::new_default().await.unwrap());
    let opts = mempalace_core::ingest::MineOptions {
        wing: "wing_test".into(),
        room_detector: Default::default(),
        ..Default::default()
    };
    mine_directory(dir.path(), backend.clone(), embedder, opts).await.unwrap();
    assert!(backend.drawer_count().await.unwrap() > 0);
}

#[tokio::test]
async fn test_mine_skips_git_and_node_modules() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    std::fs::write(dir.path().join(".git/config"), "git config content").unwrap();
    std::fs::write(dir.path().join("real.md"), "Real content here.").unwrap();

    let backend = Arc::new(SurrealBackend::connect_memory("mp", "p").await.unwrap());
    let embedder = Arc::new(mempalace_core::embedder::FastEmbedder::new_default().await.unwrap());
    mine_directory(dir.path(), backend.clone(), embedder, Default::default()).await.unwrap();

    let drawers = backend.list_drawers(Default::default(), 100).await.unwrap();
    assert!(drawers.iter().all(|d| !d.source_file.as_deref().unwrap_or("").contains(".git")));
}
```

Add `tempfile = "3"` to dev-dependencies.

**Step 2: Run — expect FAIL**

**Step 3: Implement miner**

Walk directory with `walkdir`, skip `SKIP_DIRS` (`.git`, `node_modules`, `__pycache__`, `.venv`, `dist`, `build`, `.next`, `.mempalace`). For each accepted file: read → chunk (paragraph) → embed each chunk → `add_drawer`.

Room detection: simple heuristic from path (`auth` in path → room = `auth`, etc.) matching Python `room_detector_local.py` logic.

**Step 4: Run — expect PASS**

**Step 5: Commit**

```bash
git commit -am "feat(core): project file miner"
```

---

### Task 9.2: Conversation miner

**Files:**
- Create: `crates/mempalace-core/src/ingest/convo_miner.rs`
- Create: `crates/mempalace-core/tests/convo_miner.rs`

**Step 1: Write failing tests**

```rust
use mempalace_core::ingest::convo_miner::mine_conversations;
use mempalace_surreal::SurrealBackend;
use std::sync::Arc;
use tempfile::TempDir;

#[tokio::test]
async fn test_convo_mine_chunks_by_exchange_pair() {
    let dir = TempDir::new().unwrap();
    let transcript = "> What is Rust?\nRust is a systems language.\n> Why?\nMemory safety.\n> More?\nYes more detail.";
    std::fs::write(dir.path().join("chat.txt"), transcript).unwrap();

    let backend = Arc::new(SurrealBackend::connect_memory("mp", "p").await.unwrap());
    let embedder = Arc::new(mempalace_core::embedder::FastEmbedder::new_default().await.unwrap());
    mine_conversations(dir.path(), backend.clone(), embedder, Default::default()).await.unwrap();

    assert_eq!(backend.drawer_count().await.unwrap(), 3);
}
```

**Step 2: Implement** — reuses `normalize_content()` + `chunk_exchanges()` from Phase 2.

**Step 3: Run — expect PASS**

**Step 4: Commit**

```bash
git commit -am "feat(core): conversation miner with exchange-pair chunking"
```

---

## Phase 10 — Reranker Trait & Implementations

### Task 10.1: All four rerankers

**Files:**
- Create: `crates/mempalace-core/src/reranker/mod.rs`
- Create: `crates/mempalace-core/src/reranker/passthrough.rs`
- Create: `crates/mempalace-core/src/reranker/rrf.rs`
- Create: `crates/mempalace-core/src/reranker/llm.rs`
- Create: `crates/mempalace-core/tests/reranker.rs`

**Step 1: Write failing tests**

```rust
use mempalace_core::reranker::{Reranker, PassthroughReranker, ReciprocRankFusion};
use mempalace_core::storage::types::*;

fn make_hits(scores: &[f32]) -> Vec<DrawerHit> {
    scores.iter().enumerate().map(|(i, &s)| DrawerHit {
        drawer: Drawer { id: i.to_string(), content: format!("hit {i}"),
            wing: "w".into(), room: "r".into(), hall: "h".into(),
            source_file: None, date: None, importance: 1.0, embedding: None },
        similarity: s,
    }).collect()
}

#[test]
fn test_passthrough_preserves_order() {
    let hits = make_hits(&[0.9, 0.7, 0.5]);
    let reranked = PassthroughReranker.rerank("query", hits.clone());
    assert_eq!(reranked[0].similarity, 0.9);
    assert_eq!(reranked[2].similarity, 0.5);
}

#[test]
fn test_rrf_merges_two_lists() {
    let list_a = make_hits(&[0.9, 0.7]);
    let list_b = make_hits(&[0.8, 0.6]);
    let merged = ReciprocRankFusion::new(60).merge(vec![list_a, list_b]);
    assert!(!merged.is_empty());
    // RRF score = sum of 1/(k + rank) for each list
}

#[test]
fn test_reranker_is_object_safe() {
    let r: Box<dyn Reranker> = Box::new(PassthroughReranker);
    let hits = make_hits(&[0.5]);
    let result = r.rerank("q", hits);
    assert_eq!(result.len(), 1);
}
```

**Step 2: Implement trait and rerankers**

```rust
// src/reranker/mod.rs
pub trait Reranker: Send + Sync {
    fn rerank(&self, query: &str, candidates: Vec<DrawerHit>) -> Vec<DrawerHit>;
}

pub struct PassthroughReranker;
impl Reranker for PassthroughReranker {
    fn rerank(&self, _query: &str, candidates: Vec<DrawerHit>) -> Vec<DrawerHit> { candidates }
}
```

RRF: `score(doc) = Σ 1/(k + rank_in_list_i)` where k=60. Takes `Vec<Vec<DrawerHit>>` → merged `Vec<DrawerHit>`.

`LlmReranker`: async HTTP POST to `reranker_endpoint` with query + candidates, parses response to get reordered IDs. Implements `Reranker` via a blocking runtime wrapper (or use `async-trait` + make `Reranker` async).

**Step 3: Run — expect PASS**

```bash
cargo test --package mempalace-core reranker
```

**Step 4: Commit**

```bash
git commit -am "feat(core): reranker trait + passthrough/RRF/LLM implementations"
```

---

## Phase 11 — MCP Server (19 Tools, SSE)

Reference: `~/Projects/references/baseline/mempalace/mempalace/mcp_server.py`

### Task 11.1: MCP tool definitions & axum SSE server

**Files:**
- Create: `src/mcp/mod.rs`
- Create: `src/mcp/tools.rs`
- Create: `src/mcp/handlers.rs`
- Create: `src/mcp/sse.rs`
- Create: `src/mcp/server.rs`
- Create: `tests/mcp_server.rs`

Add to root `Cargo.toml` dependencies:
```toml
axum             = { version = "0.7", features = ["macros"] }
tower            = "0.4"
tower-http       = { version = "0.5", features = ["cors", "trace"] }
tokio-stream     = "0.1"
serde_json.workspace = true
reqwest          = { version = "0.12", features = ["json"], optional = true }
```

**Step 1: Write failing tests**

```rust
// tests/mcp_server.rs
use axum::http::StatusCode;
use axum_test::TestServer;

async fn make_test_server() -> TestServer {
    let app = mempalace_rs::mcp::build_app(test_app_state().await).await;
    TestServer::new(app).unwrap()
}

#[tokio::test]
async fn test_health_endpoint_returns_200() {
    let server = make_test_server().await;
    let resp = server.get("/health").await;
    resp.assert_status_ok();
}

#[tokio::test]
async fn test_mcp_list_tools_returns_19_tools() {
    let server = make_test_server().await;
    let resp = server.post("/mcp").json(&serde_json::json!({
        "jsonrpc": "2.0", "id": 1,
        "method": "tools/list", "params": {}
    })).await;
    resp.assert_status_ok();
    let body: serde_json::Value = resp.json();
    let tools = body["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 19);
}

#[tokio::test]
async fn test_mempalace_status_tool_returns_palace_info() {
    let server = make_test_server().await;
    let resp = server.post("/mcp").json(&serde_json::json!({
        "jsonrpc": "2.0", "id": 2,
        "method": "tools/call",
        "params": { "name": "mempalace_status", "arguments": {} }
    })).await;
    resp.assert_status_ok();
    let body: serde_json::Value = resp.json();
    assert!(body["result"]["content"][0]["text"].as_str().unwrap().contains("total_drawers"));
}

#[tokio::test]
async fn test_sse_endpoint_streams_events() {
    let server = make_test_server().await;
    // SSE connect
    let resp = server.get("/mcp/sse").await;
    assert_eq!(resp.status_code(), StatusCode::OK);
    let ct = resp.headers().get("content-type").unwrap().to_str().unwrap();
    assert!(ct.contains("text/event-stream"));
}
```

Add `axum-test = "0.6"` to dev-dependencies.

**Step 2: Run — expect FAIL**

```bash
cargo test --bin mempalace-rs mcp_server
```

**Step 3: Implement MCP server**

The 19 tools (matching Python exactly):

**Palace read:** `mempalace_status`, `mempalace_list_wings`, `mempalace_list_rooms`, `mempalace_get_taxonomy`, `mempalace_search`, `mempalace_check_duplicate`, `mempalace_get_aaak_spec`

**Palace write:** `mempalace_add_drawer`, `mempalace_delete_drawer`

**Knowledge graph:** `mempalace_kg_query`, `mempalace_kg_add`, `mempalace_kg_invalidate`, `mempalace_kg_timeline`, `mempalace_kg_stats`

**Navigation:** `mempalace_traverse`, `mempalace_find_tunnels`, `mempalace_graph_stats`

**Agent diary:** `mempalace_diary_write`, `mempalace_diary_read`

Each tool is a struct implementing a `McpTool` trait:

```rust
#[async_trait]
pub trait McpTool: Send + Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn input_schema(&self) -> serde_json::Value;
    async fn call(&self, args: serde_json::Value, ctx: &AppState) -> anyhow::Result<serde_json::Value>;
}
```

SSE route `/mcp/sse` streams `data: {json}\n\n` events using `axum::response::sse::Sse`.

Streaming responses: tool calls may produce multiple SSE events. Use `tokio::sync::mpsc` internally, convert to `Stream` for axum SSE.

AAAK spec and palace protocol strings are embedded as `const` strings in `tools.rs`, returned verbatim by `mempalace_status` and `mempalace_get_aaak_spec` — matching the Python `AAAK_SPEC` and `PALACE_PROTOCOL` constants.

**Step 4: Run — expect PASS**

```bash
cargo test --bin mempalace-rs mcp_server
```

**Step 5: Commit**

```bash
git commit -am "feat: MCP server — 19 tools, SSE streaming, JSON-RPC 2.0"
```

---

## Phase 12 — CLI

### Task 12.1: All subcommands

**Files:**
- Create: `src/cli/mod.rs`
- Create: `src/cli/commands/init.rs`
- Create: `src/cli/commands/mine.rs`
- Create: `src/cli/commands/search.rs`
- Create: `src/cli/commands/wake_up.rs`
- Create: `src/cli/commands/status.rs`
- Create: `src/cli/commands/serve.rs`
- Create: `src/cli/commands/migrate.rs`
- Modify: `src/main.rs`
- Create: `tests/cli.rs`

**Step 1: Write failing tests (using `assert_cmd`)**

```rust
// tests/cli.rs
use assert_cmd::Command;

#[test]
fn test_help_exits_zero() {
    Command::cargo_bin("mempalace-rs").unwrap()
        .arg("--help")
        .assert()
        .success();
}

#[test]
fn test_status_exits_zero_with_empty_palace() {
    Command::cargo_bin("mempalace-rs").unwrap()
        .arg("status")
        .env("MEMPALACE_PALACE_PATH", "/tmp/mempalace-test-empty")
        .assert()
        .success();
}

#[test]
fn test_search_requires_query_argument() {
    Command::cargo_bin("mempalace-rs").unwrap()
        .arg("search")
        .assert()
        .failure();
}

#[test]
fn test_mine_requires_directory_argument() {
    Command::cargo_bin("mempalace-rs").unwrap()
        .arg("mine")
        .assert()
        .failure();
}

#[test]
fn test_serve_starts_on_custom_port() {
    // spawn serve in background, hit health endpoint, kill
    let mut child = Command::cargo_bin("mempalace-rs").unwrap()
        .args(["serve", "--port", "19999"])
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let resp = reqwest::blocking::get("http://localhost:19999/health");
    child.kill().unwrap();
    assert!(resp.is_ok());
}
```

Add `assert_cmd = "2"` and `reqwest = { version = "0.12", features = ["blocking"] }` to dev-deps.

**Step 2: Implement CLI**

```rust
// src/main.rs
mod cli;
mod mcp;

use clap::Parser;
use cli::{Cli, Commands};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let cli = Cli::parse();
    cli::run(cli).await
}
```

```rust
// src/cli/mod.rs
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "mempalace-rs", about = "AI memory palace — store, search, remember")]
pub struct Cli {
    #[arg(long, env = "MEMPALACE_PALACE_PATH", global = true)]
    pub palace: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Guided onboarding and AAAK bootstrap
    Init { dir: PathBuf },
    /// Mine project files or conversations into the palace
    Mine {
        dir: PathBuf,
        #[arg(long, default_value = "projects")]
        mode: String,
        #[arg(long)]
        wing: Option<String>,
    },
    /// Semantic search across the palace
    Search {
        query: String,
        #[arg(long)] wing: Option<String>,
        #[arg(long)] room: Option<String>,
        #[arg(short = 'n', long, default_value = "5")]
        results: usize,
    },
    /// Load L0 + L1 wake-up context
    WakeUp {
        #[arg(long)] wing: Option<String>,
    },
    /// Palace overview
    Status,
    /// Start HTTP MCP server
    Serve {
        #[arg(long, env = "MEMPALACE_HTTP_PORT", default_value = "8080")]
        port: u16,
        #[arg(long, env = "MEMPALACE_HTTP_HOST", default_value = "127.0.0.1")]
        host: String,
    },
    /// Health check (used by Docker HEALTHCHECK)
    Health,
    /// Migrate a Python MemPalace ChromaDB palace to SurrealDB
    Migrate {
        #[arg(long)] from_chromadb: PathBuf,
        #[arg(long)] to: PathBuf,
    },
    /// Split concatenated transcripts into per-session files
    Split {
        dir: PathBuf,
        #[arg(long)] dry_run: bool,
        #[arg(long, default_value = "1")]
        min_sessions: usize,
    },
}
```

**Step 3: Run — expect PASS**

```bash
cargo test --test cli
```

**Step 4: Commit**

```bash
git commit -am "feat: CLI — all subcommands (init, mine, search, wake-up, status, serve, migrate, split)"
```

---

## Phase 13 — Cross-Compilation CI Matrix

### Task 13.1: GitHub Actions CI

**Files:**
- Create: `.github/workflows/ci.yml`
- Create: `.github/workflows/cross-compile.yml`

**Step 1: Create unit test CI**

```yaml
# .github/workflows/ci.yml
name: CI
on: [push, pull_request]

jobs:
  test:
    runs-on: ${{ matrix.os }}
    strategy:
      matrix:
        os: [ubuntu-latest, macos-latest, windows-latest]
        rust: [stable]
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: Swatinem/rust-cache@v2
      - run: cargo test --workspace
      - run: cargo clippy --workspace -- -D warnings
      - run: cargo fmt --all -- --check

  integration:
    runs-on: ubuntu-latest
    needs: test
    services:
      surrealdb:
        image: surrealdb/surrealdb:latest
        options: >-
          --health-cmd "/surreal isready --conn http://localhost:8000"
          --health-interval 5s --health-retries 10
        ports: ["8001:8000"]
        env:
          SURREAL_USER: root
          SURREAL_PASS: root
      postgres:
        image: pgvector/pgvector:pg17
        env:
          POSTGRES_USER: mempalace
          POSTGRES_PASSWORD: mempalace
          POSTGRES_DB: mempalace_test
        ports: ["5433:5432"]
        options: >-
          --health-cmd "pg_isready -U mempalace"
          --health-interval 5s --health-retries 10
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: Swatinem/rust-cache@v2
      - run: cargo test --features integration -- --nocapture
        env:
          SURREAL_URL: ws://localhost:8001/rpc
          DATABASE_URL: postgres://mempalace:mempalace@localhost:5433/mempalace_test
```

**Step 2: Create cross-compile CI**

```yaml
# .github/workflows/cross-compile.yml
name: Cross Compile
on:
  push:
    branches: [main]

jobs:
  cross:
    runs-on: ubuntu-latest
    strategy:
      matrix:
        target:
          - aarch64-unknown-linux-gnu
          - x86_64-pc-windows-gnu
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with: { targets: "${{ matrix.target }}" }
      - uses: taiki-e/setup-cross-toolchain-action@v1
        with: { target: "${{ matrix.target }}" }
      - run: cargo build --release --target ${{ matrix.target }} --features "http-server,surreal-ws"

  wasm:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with: { targets: wasm32-unknown-unknown }
      - run: cargo build --target wasm32-unknown-unknown --no-default-features --features wasm
```

**Step 3: Commit**

```bash
git add .github/
git commit -m "ci: unit, integration, and cross-compile workflows"
```

---

## Phase 14 — Full Integration Test Suite

### Task 14.1: Docker Compose integration test coverage

**Files:**
- Modify: `docker-compose.test.yml`
- Create: `scripts/integration-test.sh` (extend from Phase 4)
- Create: `tests/integration/surreal_full.rs`
- Create: `tests/integration/pg_full.rs`
- Create: `tests/integration/mcp_full.rs`
- Create: `tests/integration/mod.rs`

**Step 1: Extend `docker-compose.test.yml` for full suite**

Add both backends, the mempalace server in each mode:

```yaml
services:
  # ... existing surrealdb-test and postgres-test ...

  mempalace-surreal-test:
    build: { context: ., args: { FEATURES: "http-server,surreal-ws" } }
    environment:
      MEMPALACE_STORAGE: surrealdb
      SURREAL_URL: ws://surrealdb-test:8001/rpc
      MEMPALACE_HTTP_PORT: 8080
    ports: ["18080:8080"]
    depends_on:
      surrealdb-test: { condition: service_healthy }
    healthcheck:
      test: ["CMD", "mempalace-rs", "health"]
      interval: 5s
      retries: 10

  mempalace-pg-test:
    build: { context: ., args: { FEATURES: "http-server,pg" } }
    environment:
      MEMPALACE_STORAGE: postgres
      DATABASE_URL: postgres://mempalace:mempalace@postgres-test:5432/mempalace_test
      MEMPALACE_HTTP_PORT: 8080
    ports: ["18081:8080"]
    depends_on:
      postgres-test: { condition: service_healthy }
    healthcheck:
      test: ["CMD", "mempalace-rs", "health"]
      interval: 5s
      retries: 10
```

**Step 2: Write full integration tests**

```rust
// tests/integration/surreal_full.rs
#![cfg(feature = "integration")]
//! Full-stack integration tests against live SurrealDB server.
//! Requires: docker compose -f docker-compose.test.yml up -d

use mempalace_surreal::SurrealBackend;
use mempalace_core::{
    storage::{StorageBackend, types::*},
    layers::MemoryStack,
    knowledge_graph::KnowledgeGraph,
    palace_graph::PalaceGraph,
    embedder::FastEmbedder,
    ingest::{miner::mine_directory, MineOptions},
};
use std::sync::Arc;
use tempfile::TempDir;

const SURREAL_URL: &str = "ws://localhost:8001/rpc";

async fn make_stack() -> (Arc<SurrealBackend>, MemoryStack) {
    let backend = Arc::new(SurrealBackend::connect_ws(SURREAL_URL, "mempalace", "palace_integration_test").await.unwrap());
    let embedder = Arc::new(FastEmbedder::new_default().await.unwrap());
    let stack = MemoryStack::new(backend.clone(), embedder, None);
    (backend, stack)
}

#[tokio::test]
async fn test_end_to_end_mine_search_recall() {
    let (backend, stack) = make_stack().await;

    // Create temp content
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("auth.md"),
        "We decided to migrate authentication to Clerk because Auth0 was too expensive.").unwrap();
    std::fs::write(dir.path().join("graphql.md"),
        "Switched from REST to GraphQL because we needed flexible queries.").unwrap();

    let embedder = Arc::new(FastEmbedder::new_default().await.unwrap());
    let opts = MineOptions { wing: "wing_myapp".into(), ..Default::default() };
    mine_directory(dir.path(), backend.clone(), embedder, opts).await.unwrap();

    assert!(backend.drawer_count().await.unwrap() >= 2);

    // L3 search should find auth content
    let result = stack.search("authentication migration", Some("wing_myapp"), None, 3).await.unwrap();
    assert!(result.to_lowercase().contains("auth") || result.to_lowercase().contains("clerk"));

    // Wake-up L0+L1 should be under 1000 tokens
    let wakeup = stack.wake_up(None).await.unwrap();
    assert!(wakeup.len() / 4 < 1000);
}

#[tokio::test]
async fn test_knowledge_graph_full_lifecycle() {
    let (backend, _stack) = make_stack().await;
    let kg = KnowledgeGraph::new(backend.clone());

    kg.add_triple("Kai", "works_on", "Orion", Some("2025-06-01"), None, 1.0, None, None).await.unwrap();
    kg.add_triple("Kai", "recommended", "Clerk", Some("2026-01-15"), None, 1.0, None, None).await.unwrap();
    kg.add_triple("Maya", "assigned_to", "auth-migration", Some("2026-01-15"), None, 1.0, None, None).await.unwrap();

    // Temporal query: both facts should appear at 2026-02
    let facts = kg.query_entity("Kai", Some("2026-02-01"), "outgoing").await.unwrap();
    assert!(facts.iter().any(|f| f.predicate == "recommended"));

    // Invalidate Kai on Orion
    kg.invalidate("Kai", "works_on", "Orion", Some("2026-03-01")).await.unwrap();

    let after = kg.query_entity("Kai", Some("2026-04-01"), "outgoing").await.unwrap();
    assert!(after.iter().filter(|f| f.predicate == "works_on").all(|f| !f.current));

    // Timeline for Kai should be chronological
    let timeline = kg.timeline(Some("Kai")).await.unwrap();
    assert!(timeline.len() >= 2);
}

#[tokio::test]
async fn test_palace_graph_tunnels_detected() {
    let (backend, _stack) = make_stack().await;

    // Add same room in two wings — creates a tunnel
    for (wing, id) in [("wing_kai", "pg_d1"), ("wing_driftwood", "pg_d2")] {
        let d = Drawer { id: id.into(), content: "auth discussion".into(),
            wing: wing.into(), room: "auth-migration".into(), hall: "hall_facts".into(),
            source_file: None, date: None, importance: 3.0, embedding: None };
        backend.add_drawer(d).await.unwrap();
    }

    let graph = PalaceGraph::build(&**backend).await.unwrap();
    let tunnels = graph.find_tunnels(Some("wing_kai"), Some("wing_driftwood"));
    assert!(!tunnels.is_empty());
    assert!(tunnels.iter().any(|t| t.room == "auth-migration"));
}
```

```rust
// tests/integration/mcp_full.rs
#![cfg(feature = "integration")]
//! Integration tests for MCP HTTP server running against live SurrealDB.
//! Requires mempalace-surreal-test container on :18080

use reqwest::Client;

const MCP_URL: &str = "http://localhost:18080";

#[tokio::test]
async fn test_mcp_server_health() {
    let client = Client::new();
    let resp = client.get(format!("{MCP_URL}/health")).send().await.unwrap();
    assert_eq!(resp.status(), 200);
}

#[tokio::test]
async fn test_mcp_status_tool_responds() {
    let client = Client::new();
    let resp = client.post(format!("{MCP_URL}/mcp"))
        .json(&serde_json::json!({
            "jsonrpc": "2.0", "id": 1,
            "method": "tools/call",
            "params": { "name": "mempalace_status", "arguments": {} }
        }))
        .send().await.unwrap();
    assert_eq!(resp.status(), 200);
    let body: serde_json::Value = resp.json().await.unwrap();
    assert!(body["result"].is_object());
}

#[tokio::test]
async fn test_mcp_search_with_no_drawers_returns_empty() {
    let client = Client::new();
    let resp = client.post(format!("{MCP_URL}/mcp"))
        .json(&serde_json::json!({
            "jsonrpc": "2.0", "id": 2,
            "method": "tools/call",
            "params": {
                "name": "mempalace_search",
                "arguments": { "query": "nonexistent query xyz123", "n_results": 5 }
            }
        }))
        .send().await.unwrap();
    assert_eq!(resp.status(), 200);
}

#[tokio::test]
async fn test_mcp_pg_backend_health() {
    // Tests against the PG-backed container on :18081
    let client = Client::new();
    let resp = client.get("http://localhost:18081/health").send().await.unwrap();
    assert_eq!(resp.status(), 200);
}
```

**Step 3: Final integration test runner script**

```bash
#!/usr/bin/env bash
# scripts/integration-test.sh
set -euo pipefail

COLOR_GREEN='\033[0;32m'
COLOR_RED='\033[0;31m'
NC='\033[0m'

log() { echo -e "${COLOR_GREEN}==> $1${NC}"; }
fail() { echo -e "${COLOR_RED}FAIL: $1${NC}"; exit 1; }

log "Building Docker images..."
docker compose -f docker-compose.test.yml build

log "Starting all test services..."
docker compose -f docker-compose.test.yml up -d --wait || fail "Services failed to start"

log "Running unit tests (no Docker required)..."
cargo test --workspace 2>&1 | tee /tmp/unit-test.log
grep -q "FAILED" /tmp/unit-test.log && fail "Unit tests failed"

log "Running SurrealDB integration tests..."
SURREAL_URL=ws://localhost:8001/rpc \
  DATABASE_URL=postgres://mempalace:mempalace@localhost:5433/mempalace_test \
  cargo test --package mempalace-surreal --features integration -- --nocapture \
  2>&1 | tee /tmp/surreal-integration.log
grep -q "FAILED" /tmp/surreal-integration.log && fail "SurrealDB integration tests failed"

log "Running PostgreSQL integration tests..."
SURREAL_URL=ws://localhost:8001/rpc \
  DATABASE_URL=postgres://mempalace:mempalace@localhost:5433/mempalace_test \
  cargo test --package mempalace-pg --features integration -- --nocapture \
  2>&1 | tee /tmp/pg-integration.log
grep -q "FAILED" /tmp/pg-integration.log && fail "PG integration tests failed"

log "Running full MCP server integration tests..."
SURREAL_URL=ws://localhost:8001/rpc \
  DATABASE_URL=postgres://mempalace:mempalace@localhost:5433/mempalace_test \
  cargo test --features integration -- --nocapture \
  2>&1 | tee /tmp/full-integration.log
grep -q "FAILED" /tmp/full-integration.log && fail "Full integration tests failed"

log "Tearing down test services..."
docker compose -f docker-compose.test.yml down -v

echo ""
log "ALL INTEGRATION TESTS PASSED ✓"
echo ""
echo "Coverage:"
echo "  ✓ Unit tests (no Docker) — all platforms"
echo "  ✓ SurrealDB embedded (in-memory) — Phase 4 unit tests"
echo "  ✓ SurrealDB server (Docker) — Phase 4 integration"
echo "  ✓ PostgreSQL + pgvector (Docker) — Phase 5 integration"
echo "  ✓ Full stack: mine→search→recall→KG→graph (SurrealDB server)"
echo "  ✓ MCP server HTTP: both SurrealDB (:18080) and PG (:18081) backends"
```

```bash
chmod +x scripts/integration-test.sh
git add scripts/ tests/integration/ docker-compose.test.yml .github/
git commit -m "test: full integration test suite for all storage configurations"
```

---

## Final Verification

After all phases complete, run the full suite:

```bash
# Unit tests — must pass on every commit (no Docker)
cargo test --workspace

# Lint — zero warnings
cargo clippy --workspace -- -D warnings

# Integration tests — run before merge to main
./scripts/integration-test.sh

# Build all cross-compile targets
cargo build --release --target aarch64-unknown-linux-gnu --features "http-server,surreal-ws"
cargo build --target wasm32-unknown-unknown --no-default-features --features wasm
```

Feature parity checklist against Python version:

| Feature | Python module | Rust equivalent | Status |
|---------|--------------|-----------------|--------|
| AAAK compression | `dialect.py` | `mempalace-core/src/dialect/` | Phase 1 |
| Chat normalization | `normalize.py` | `mempalace-core/src/normalize/` | Phase 2 |
| Config | `config.py` | `mempalace-core/src/config.rs` | Phase 3 |
| Storage abstraction | — | `mempalace-core/src/storage/` | Phase 3 |
| Embeddings | ChromaDB default | `mempalace-core/src/embedder.rs` | Phase 3 |
| SurrealDB backend | ChromaDB | `mempalace-surreal/` | Phase 4 |
| PostgreSQL backend | — | `mempalace-pg/` | Phase 5 |
| Knowledge graph | `knowledge_graph.py` | `mempalace-core/src/knowledge_graph/` | Phase 6 |
| Palace graph | `palace_graph.py` | `mempalace-core/src/palace_graph.rs` | Phase 7 |
| Memory stack (L0–L3) | `layers.py` | `mempalace-core/src/layers/` | Phase 8 |
| Project miner | `miner.py` | `mempalace-core/src/ingest/miner.rs` | Phase 9 |
| Convo miner | `convo_miner.py` | `mempalace-core/src/ingest/convo_miner.rs` | Phase 9 |
| Reranker | — | `mempalace-core/src/reranker/` | Phase 10 |
| MCP server (19 tools) | `mcp_server.py` | `src/mcp/` | Phase 11 |
| CLI | `cli.py` | `src/cli/` | Phase 12 |
| Cross-compilation | — | `.github/workflows/cross-compile.yml` | Phase 13 |
| Integration tests | — | `scripts/integration-test.sh` | Phase 14 |
