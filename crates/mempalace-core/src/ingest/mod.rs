pub mod convo_miner;
pub mod miner;

/// Options for mining files into the palace.
#[derive(Debug, Default, Clone)]
pub struct MineOptions {
    /// Wing to assign all mined drawers to.
    pub wing: String,
    /// Room detector: keyword rules for detecting room from file path/content.
    pub room_detector: RoomDetector,
}

/// Simple keyword-based room detector, matching the Python `room_detector_local.py` logic.
#[derive(Debug, Default, Clone)]
pub struct RoomDetector {
    /// Custom rules: (keyword_in_path, room_name). Checked before defaults.
    pub custom_rules: Vec<(String, String)>,
}

impl RoomDetector {
    /// Detect the room name from a file path string.
    pub fn detect(&self, path_str: &str) -> String {
        // Custom rules take precedence
        for (keyword, room) in &self.custom_rules {
            if path_str.contains(keyword.as_str()) {
                return room.clone();
            }
        }
        let lower = path_str.to_lowercase();
        // Auth / sessions
        if lower.contains("auth") || lower.contains("login") || lower.contains("session") || lower.contains("oauth") {
            return "auth".into();
        }
        // API / routing
        if lower.contains("/api/") || lower.contains("endpoint") || lower.contains("route") || lower.contains("controller") {
            return "api".into();
        }
        // Backend server
        if lower.contains("server") || lower.contains("handler") || lower.contains("middleware") {
            return "backend".into();
        }
        // Database
        if lower.contains("database") || lower.contains("schema") || lower.contains("migration") || lower.contains("/db/") || lower.contains("/models/") {
            return "database".into();
        }
        // Frontend / UI
        if lower.contains("frontend") || lower.contains("/ui/") || lower.contains("component") || lower.contains("design") {
            return "frontend".into();
        }
        // Tests
        if lower.contains("test") || lower.contains("spec") || lower.contains("__test") {
            return "testing".into();
        }
        // Documentation
        if lower.contains("docs/") || lower.contains("readme") || lower.contains("changelog") || lower.contains("documentation") {
            return "documentation".into();
        }
        // Config / scripts
        if lower.contains("config") || lower.contains("scripts/") || lower.contains("makefile") {
            return "configuration".into();
        }
        // Planning
        if lower.contains("planning") || lower.contains("meetings") || lower.contains("research") {
            return "planning".into();
        }
        "general".into()
    }
}

/// Skip directories matching the standard ignore list.
pub(crate) fn is_skip_entry(entry: &walkdir::DirEntry) -> bool {
    if !entry.file_type().is_dir() {
        return false;
    }
    const SKIP_DIRS: &[&str] = &[
        ".git", "node_modules", "__pycache__", ".venv", "venv", "env",
        "dist", "build", ".next", ".mempalace", "target", "coverage",
    ];
    entry.file_name()
        .to_str()
        .map(|name| SKIP_DIRS.contains(&name))
        .unwrap_or(false)
}

/// Compute a SHA-256 hex digest of the given content string.
pub(crate) fn compute_hash(content: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(content.as_bytes()))
}
