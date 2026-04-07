use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

static STOP_WORDS: &[&str] = &[
    "the", "a", "an", "is", "are", "was", "were", "be", "been", "being", "have", "has", "had",
    "do", "does", "did", "will", "would", "could", "should", "may", "might", "shall", "can", "to",
    "of", "in", "for", "on", "with", "at", "by", "from", "as", "into", "about", "between",
    "through", "during", "before", "after", "above", "below", "up", "down", "out", "off", "over",
    "under", "again", "further", "then", "once", "here", "there", "when", "where", "why", "how",
    "all", "each", "every", "both", "few", "more", "most", "other", "some", "such", "no", "nor",
    "not", "only", "own", "same", "so", "than", "too", "very", "just", "don", "now", "and", "but",
    "or", "if", "while", "that", "this", "these", "those", "it", "its", "i", "we", "you", "he",
    "she", "they", "me", "him", "her", "us", "them", "my", "your", "his", "our", "their", "what",
    "which", "who", "whom", "also", "much", "many", "like", "because", "since", "get", "got",
    "use", "used", "using", "make", "made", "thing", "things", "way", "well", "really", "want",
    "need",
];

static DECISION_WORDS: &[&str] = &[
    "decided",
    "because",
    "instead",
    "prefer",
    "switched",
    "chose",
    "realized",
    "important",
    "key",
    "critical",
    "discovered",
    "learned",
    "conclusion",
    "solution",
    "reason",
    "why",
    "breakthrough",
    "insight",
];

static WORD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[a-zA-Z][a-zA-Z_-]{2,}").expect("valid regex"));

static SPLIT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.!?\n]+").expect("valid regex"));

static STOP_WORDS_SET: LazyLock<std::collections::HashSet<&'static str>> =
    LazyLock::new(|| STOP_WORDS.iter().copied().collect());

/// Extract up to `max_topics` significant topic words from `text`.
///
/// Algorithm:
/// 1. Find all words matching `[a-zA-Z][a-zA-Z_-]{2,}` (length ≥ 3).
/// 2. Count frequency, skip stop words.
/// 3. Boost capitalized words (+2) and CamelCase/underscore/hyphen words (+2).
/// 4. Sort by descending score, return top `max_topics` lowercased words.
pub fn extract_topics(text: &str, max_topics: usize) -> Vec<String> {
    // frequency map (case-preserved original word)
    let mut freq: HashMap<String, (usize, String)> = HashMap::new(); // lower -> (count, first_seen)

    for m in WORD_RE.find_iter(text) {
        let word = m.as_str();
        let lower = word.to_lowercase();
        if STOP_WORDS_SET.contains(lower.as_str()) {
            continue;
        }
        let entry = freq.entry(lower.clone()).or_insert((0, word.to_string()));
        entry.0 += 1;
        // keep the first seen original for boost detection
    }

    if freq.is_empty() {
        return vec![];
    }

    // Score each word
    let is_camel_or_special =
        |s: &str| s.contains('_') || s.contains('-') || s.chars().skip(1).any(|c| c.is_uppercase());
    let is_capitalized = |s: &str| s.chars().next().map(|c| c.is_uppercase()).unwrap_or(false);

    let mut scored: Vec<(String, i64)> = freq
        .into_iter()
        .map(|(lower, (count, original))| {
            let mut score = count as i64;
            if is_capitalized(&original) {
                score += 2;
            }
            if is_camel_or_special(&original) {
                score += 2;
            }
            (lower, score)
        })
        .collect();

    scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    scored.truncate(max_topics);
    scored.into_iter().map(|(w, _)| w).collect()
}

/// Extract the single most informative sentence from `text`.
///
/// Algorithm:
/// 1. Split on `[.!?\n]+`.
/// 2. Keep sentences with trimmed length > 10.
/// 3. Score: +2 per decision word, +1 if len < 80, +1 more if len < 40, -2 if len > 150.
/// 4. Return highest-scored sentence, truncated to 52 chars + "..." if len > 55.
/// 5. Empty input → `""`.
pub fn extract_key_sentence(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }

    let best = SPLIT_RE
        .split(text)
        .map(|s| s.trim())
        .filter(|s| s.len() > 10)
        .map(|sentence| {
            let s_lower = sentence.to_lowercase();
            let mut score: i64 = 0;
            for &w in DECISION_WORDS {
                if s_lower.contains(w) {
                    score += 2;
                }
            }
            let len = sentence.len();
            if len < 80 {
                score += 1;
            }
            if len < 40 {
                score += 1;
            }
            if len > 150 {
                score -= 2;
            }
            (sentence, score)
        })
        .max_by(|a, b| a.1.cmp(&b.1));

    match best {
        None => String::new(),
        Some((sentence, _)) => {
            if sentence.len() > 55 {
                let truncated: String = sentence
                    .char_indices()
                    .nth(52)
                    .map(|(i, _)| &sentence[..i])
                    .unwrap_or(sentence)
                    .to_string();
                truncated + "..."
            } else {
                sentence.to_string()
            }
        }
    }
}
