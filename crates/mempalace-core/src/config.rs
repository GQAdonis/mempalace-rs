//! MemPalace configuration types with serde roundtrip support.

use std::collections::HashMap;
use std::path::PathBuf;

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
pub enum RerankerKind {
    #[default]
    Passthrough,
    Rrf,
    CrossEncoder,
    Llm,
}

fn default_palace_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join(".mempalace")
        .join("palace")
}

fn default_collection_name() -> String {
    "mempalace_drawers".to_string()
}

fn default_reranker() -> RerankerKind {
    RerankerKind::Passthrough
}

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
    /// Load from `~/.mempalace/config.json` or return defaults if not found.
    pub fn load() -> anyhow::Result<Self> {
        let path = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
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
