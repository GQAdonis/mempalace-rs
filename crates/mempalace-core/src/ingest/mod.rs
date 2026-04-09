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
        // Default heuristics (mirrors Python room_detector_local.py)
        let lower = path_str.to_lowercase();
        if lower.contains("auth") || lower.contains("login") || lower.contains("session") {
            return "auth".into();
        }
        if lower.contains("api") || lower.contains("endpoint") || lower.contains("route") {
            return "api".into();
        }
        if lower.contains("database") || lower.contains("schema") || lower.contains("migration") {
            return "database".into();
        }
        if lower.contains("frontend") || lower.contains("ui") || lower.contains("component") {
            return "frontend".into();
        }
        if lower.contains("test") || lower.contains("spec") {
            return "testing".into();
        }
        if lower.contains("docs") || lower.contains("readme") || lower.contains("changelog") {
            return "docs".into();
        }
        "general".into()
    }
}
