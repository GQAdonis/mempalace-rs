//! Chat format normalizer — converts 5 formats to MemPalace transcript (> markers).

use serde_json::Value;

/// Normalize chat content to transcript format with `>` user markers.
///
/// `hint` is an optional file extension ("json", "jsonl") to help detection.
/// Returns the input unchanged if it's already in transcript format or unrecognized.
pub fn normalize_content(text: &str, hint: Option<&str>) -> String {
    if text.trim().is_empty() {
        return text.to_string();
    }

    // Already has ≥3 lines with > markers — pass through
    let marker_count = text.lines().filter(|l| l.trim().starts_with('>')).count();
    if marker_count >= 3 {
        return text.to_string();
    }

    let looks_json = hint.map(|h| h == "json" || h == "jsonl").unwrap_or(false)
        || text.trim().starts_with('{')
        || text.trim().starts_with('[');

    if !looks_json {
        return text.to_string();
    }

    // Try JSONL (Claude Code format) first — line-by-line JSON objects
    if let Some(result) = try_claude_code_jsonl(text) {
        return result;
    }

    // Try JSON array/object formats
    if let Ok(data) = serde_json::from_str::<Value>(text) {
        if let Some(result) = try_claude_ai_json(&data) {
            return result;
        }
        if let Some(result) = try_chatgpt_json(&data) {
            return result;
        }
        if let Some(result) = try_slack_json(&data) {
            return result;
        }
    }

    text.to_string()
}

/// Claude Code JSONL: `{"type":"user","content":[{"type":"text","text":"..."}]}`
fn try_claude_code_jsonl(text: &str) -> Option<String> {
    let mut messages: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(entry) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let msg_type = entry.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let content = entry.get("content");
        let text_val = extract_content(content);
        match msg_type {
            "user" | "human" if !text_val.is_empty() => {
                messages.push(("user".into(), text_val));
            }
            "assistant" if !text_val.is_empty() => {
                messages.push(("assistant".into(), text_val));
            }
            _ => {}
        }
    }
    if messages.len() >= 2 {
        Some(messages_to_transcript(&messages))
    } else {
        None
    }
}

/// Claude.ai JSON: `[{"role":"user","content":"..."}]` or `{"messages":[...]}`
fn try_claude_ai_json(data: &Value) -> Option<String> {
    let list = match data {
        Value::Array(arr) => arr.as_slice(),
        Value::Object(map) => {
            let inner = map.get("messages").or_else(|| map.get("chat_messages"))?;
            inner.as_array()?.as_slice()
        }
        _ => return None,
    };
    let mut messages: Vec<(String, String)> = Vec::new();
    for item in list {
        let role = item.get("role").and_then(|v| v.as_str()).unwrap_or("");
        let text = extract_content(item.get("content"));
        if text.is_empty() {
            continue;
        }
        match role {
            "user" | "human" => messages.push(("user".into(), text)),
            "assistant" | "ai" => messages.push(("assistant".into(), text)),
            _ => {}
        }
    }
    if messages.len() >= 2 {
        Some(messages_to_transcript(&messages))
    } else {
        None
    }
}

/// ChatGPT conversations.json with `mapping` tree
fn try_chatgpt_json(data: &Value) -> Option<String> {
    // Can be a single conversation object or an array of them
    let conversation = match data {
        Value::Array(arr) => arr.first()?,
        obj @ Value::Object(_) => obj,
        _ => return None,
    };
    let mapping = conversation.get("mapping")?.as_object()?;
    let mut messages: Vec<(String, String)> = Vec::new();

    // Find root node (no parent or parent is null, and has no message = synthetic root)
    let mut root_id: Option<&str> = None;
    let mut fallback_root: Option<&str> = None;
    for (node_id, node) in mapping.iter() {
        let has_parent = node.get("parent").map(|v| !v.is_null()).unwrap_or(false);
        if !has_parent {
            if node.get("message").map(|v| v.is_null()).unwrap_or(true) {
                root_id = Some(node_id.as_str());
                break;
            } else if fallback_root.is_none() {
                fallback_root = Some(node_id.as_str());
            }
        }
    }
    let start = root_id.or(fallback_root)?;
    let mut current_id = start.to_string();
    let mut visited = std::collections::HashSet::new();
    loop {
        if visited.contains(&current_id) {
            break;
        }
        visited.insert(current_id.clone());
        let node = mapping.get(&current_id)?;
        if let Some(msg) = node.get("message").filter(|m| !m.is_null()) {
            let role = msg
                .get("author")
                .and_then(|a| a.get("role"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let content = msg.get("content");
            let text = if let Some(parts) = content
                .and_then(|c| c.get("parts"))
                .and_then(|v| v.as_array())
            {
                parts
                    .iter()
                    .filter_map(|p| p.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                String::new()
            };
            if !text.trim().is_empty() {
                match role {
                    "user" => messages.push(("user".into(), text.trim().to_string())),
                    "assistant" => {
                        messages.push(("assistant".into(), text.trim().to_string()));
                    }
                    _ => {}
                }
            }
        }
        let children = node.get("children").and_then(|v| v.as_array());
        match children.and_then(|c| c.first()).and_then(|v| v.as_str()) {
            Some(next) => current_id = next.to_string(),
            None => break,
        }
    }
    if messages.len() >= 2 {
        Some(messages_to_transcript(&messages))
    } else {
        None
    }
}

/// Slack channel export: `[{"type":"message","user":"U001","text":"..."}]`
fn try_slack_json(data: &Value) -> Option<String> {
    let list = data.as_array()?;
    let mut messages: Vec<(String, String)> = Vec::new();
    let mut seen_users: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    let mut last_role = "assistant".to_string();
    for item in list {
        if item.get("type").and_then(|v| v.as_str()) != Some("message") {
            continue;
        }
        let user_id = item
            .get("user")
            .or_else(|| item.get("username"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let text = item
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if text.is_empty() || user_id.is_empty() {
            continue;
        }
        let role = if let Some(existing) = seen_users.get(&user_id) {
            existing.clone()
        } else {
            let new_role = if seen_users.is_empty() {
                "user".to_string()
            } else if last_role == "user" {
                "assistant".to_string()
            } else {
                "user".to_string()
            };
            seen_users.insert(user_id, new_role.clone());
            new_role
        };
        last_role = role.clone();
        messages.push((role, text));
    }
    if messages.len() >= 2 {
        Some(messages_to_transcript(&messages))
    } else {
        None
    }
}

/// Extract text from a JSON content value (str, array of blocks, or dict).
fn extract_content(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|p| {
                if let Value::String(s) = p {
                    Some(s.as_str())
                } else if let Some(s) = p.get("text").and_then(|v| v.as_str()) {
                    Some(s)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .to_string(),
        Some(Value::Object(map)) => map
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string(),
        _ => String::new(),
    }
}

/// Convert (role, text) pairs to transcript format with > markers for user turns.
fn messages_to_transcript(messages: &[(String, String)]) -> String {
    let mut lines = Vec::new();
    let mut i = 0;
    while i < messages.len() {
        let (role, text) = &messages[i];
        if role == "user" {
            lines.push(format!("> {text}"));
            if i + 1 < messages.len() && messages[i + 1].0 == "assistant" {
                lines.push(messages[i + 1].1.clone());
                i += 2;
            } else {
                i += 1;
            }
        } else {
            lines.push(text.clone());
            i += 1;
        }
        lines.push(String::new());
    }
    // Trim trailing blank lines
    while lines.last().map(|l: &String| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    lines.join("\n")
}
