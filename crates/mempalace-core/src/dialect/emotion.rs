/// Emotion signal keywords mapped to compact emotion codes.
/// Ported exactly from Python `_EMOTION_SIGNALS`.
static EMOTION_SIGNALS: &[(&str, &str)] = &[
    ("decided", "determ"),
    ("prefer", "convict"),
    ("worried", "anx"),
    ("excited", "excite"),
    ("frustrated", "frust"),
    ("confused", "confuse"),
    ("love", "love"),
    ("hate", "rage"),
    ("hope", "hope"),
    ("fear", "fear"),
    ("trust", "trust"),
    ("happy", "joy"),
    ("sad", "grief"),
    ("surprised", "surprise"),
    ("grateful", "grat"),
    ("curious", "curious"),
    ("wonder", "wonder"),
    ("anxious", "anx"),
    ("relieved", "relief"),
    ("satisf", "satis"),
    ("disappoint", "grief"),
    ("concern", "anx"),
];

/// Detect emotions from plain text using keyword signals.
///
/// Lowercases the text, then checks each keyword via substring matching.
/// Deduplicates codes and caps results at 3.
pub fn detect_emotions(text: &str) -> Vec<String> {
    let text_lower = text.to_lowercase();
    let mut detected: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();

    for (keyword, code) in EMOTION_SIGNALS {
        if text_lower.contains(keyword) && !seen.contains(code) {
            detected.push(code.to_string());
            seen.insert(code);
        }
    }

    detected.truncate(3);
    detected
}

/// Encode a slice of emotion strings into a compact `+`-joined string.
///
/// Takes up to 3 emotions; empty slice returns `""`.
pub fn encode_emotions(emotions: &[String]) -> String {
    emotions[..emotions.len().min(3)].join("+")
}
