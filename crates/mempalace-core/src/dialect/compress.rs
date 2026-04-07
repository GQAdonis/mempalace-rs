//! AAAK Dialect compress pipeline.
//! Combines entity detection, topic extraction, emotion codes, and flag detection
//! into a compact pipe-separated representation.

use super::{emotion, flags, topics};

#[derive(Default)]
pub struct DialectConfig {
    /// Known entity name → short code, e.g. "Alice" → "ALC"
    pub entity_codes: std::collections::HashMap<String, String>,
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
    pub fn new(config: DialectConfig) -> Self {
        Self { config }
    }

    /// Compress plain text into AAAK Dialect format (~30x smaller).
    ///
    /// Output format:
    /// - No metadata: `0:ENTITIES|topics|"key quote"|emotions|FLAGS`
    /// - With metadata: `wing|room|date|source\n0:ENTITIES|topics|"key quote"|emotions|FLAGS`
    pub fn compress(&self, text: &str, meta: Option<&CompressMetadata<'_>>) -> String {
        let entities = self.detect_entities(text);
        let entity_str = if entities.is_empty() {
            "???".to_string()
        } else {
            entities.join("+")
        };

        let topic_words = topics::extract_topics(text, 3);
        let topic_str = if topic_words.is_empty() {
            "misc".to_string()
        } else {
            topic_words.join("_")
        };

        let quote = topics::extract_key_sentence(text);
        let emotions = emotion::detect_emotions(text);
        let emotion_str = emotion::encode_emotions(&emotions);
        let flag_list = flags::detect_flags(text);
        let flag_str = flag_list.join("+");

        let mut lines = Vec::new();

        if let Some(m) = meta
            && (m.wing.is_some() || m.source_file.is_some())
        {
            let stem = m
                .source_file
                .map(|s| {
                    std::path::Path::new(s)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or(s)
                })
                .unwrap_or("?");
            lines.push(format!(
                "{}|{}|{}|{}",
                m.wing.unwrap_or("?"),
                m.room.unwrap_or("?"),
                m.date.unwrap_or("?"),
                stem,
            ));
        }

        let mut body_parts = vec![format!("0:{entity_str}"), topic_str];
        if !quote.is_empty() {
            body_parts.push(format!("\"{quote}\""));
        }
        if !emotion_str.is_empty() {
            body_parts.push(emotion_str);
        }
        if !flag_str.is_empty() {
            body_parts.push(flag_str);
        }
        lines.push(body_parts.join("|"));

        lines.join("\n")
    }

    /// Detect entity codes from text using known entity_codes map, then capitalized-word fallback.
    fn detect_entities(&self, text: &str) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();

        // Check known entity codes first
        for (name, code) in &self.config.entity_codes {
            if text.to_lowercase().contains(&name.to_lowercase()) && !found.contains(code) {
                found.push(code.clone());
            }
        }

        if found.is_empty() {
            // Fallback: capitalized mid-sentence words (skip first word of sentence)
            let words: Vec<&str> = text.split_whitespace().collect();
            for (i, w) in words.iter().enumerate() {
                let clean: String = w.chars().filter(|c| c.is_alphabetic()).collect();
                if clean.len() >= 2
                    && clean
                        .chars()
                        .next()
                        .map(|c| c.is_uppercase())
                        .unwrap_or(false)
                    && clean[1..].chars().all(|c| c.is_lowercase())
                    && i > 0
                {
                    let code: String = clean.chars().take(3).collect::<String>().to_uppercase();
                    if !found.contains(&code) {
                        found.push(code);
                    }
                    if found.len() >= 3 {
                        break;
                    }
                }
            }
        }

        found.sort();
        found.into_iter().take(3).collect()
    }

    /// Rough token estimate: 1 token ≈ 3 chars for structured text.
    pub fn token_count(text: &str) -> usize {
        text.len() / 3
    }

    pub fn compression_ratio(original: &str, compressed: &str) -> f64 {
        Self::token_count(original) as f64 / Self::token_count(compressed).max(1) as f64
    }
}
