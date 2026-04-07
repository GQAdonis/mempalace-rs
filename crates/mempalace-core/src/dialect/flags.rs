/// Flag signal keywords mapped to importance flags.
/// Ported exactly from Python `_FLAG_SIGNALS`.
static FLAG_SIGNALS: &[(&str, &str)] = &[
    ("decided", "DECISION"),
    ("chose", "DECISION"),
    ("switched", "DECISION"),
    ("migrated", "DECISION"),
    ("replaced", "DECISION"),
    ("instead of", "DECISION"),
    ("because", "DECISION"),
    ("founded", "ORIGIN"),
    ("created", "ORIGIN"),
    ("started", "ORIGIN"),
    ("born", "ORIGIN"),
    ("launched", "ORIGIN"),
    ("first time", "ORIGIN"),
    ("core", "CORE"),
    ("fundamental", "CORE"),
    ("essential", "CORE"),
    ("principle", "CORE"),
    ("belief", "CORE"),
    ("always", "CORE"),
    ("never forget", "CORE"),
    ("turning point", "PIVOT"),
    ("changed everything", "PIVOT"),
    ("realized", "PIVOT"),
    ("breakthrough", "PIVOT"),
    ("epiphany", "PIVOT"),
    ("api", "TECHNICAL"),
    ("database", "TECHNICAL"),
    ("architecture", "TECHNICAL"),
    ("deploy", "TECHNICAL"),
    ("infrastructure", "TECHNICAL"),
    ("algorithm", "TECHNICAL"),
    ("framework", "TECHNICAL"),
    ("server", "TECHNICAL"),
    ("config", "TECHNICAL"),
];

/// Detect importance flags from plain text using keyword signals.
///
/// Lowercases the text, then checks each keyword via substring matching.
/// Deduplicates flags and caps results at 3.
pub fn detect_flags(text: &str) -> Vec<String> {
    let text_lower = text.to_lowercase();
    let mut detected: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();

    for (keyword, flag) in FLAG_SIGNALS {
        if text_lower.contains(keyword) && !seen.contains(flag) {
            detected.push(flag.to_string());
            seen.insert(flag);
        }
    }

    detected.truncate(3);
    detected
}
