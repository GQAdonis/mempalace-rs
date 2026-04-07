use mempalace_core::dialect::{Dialect, CompressMetadata, DialectConfig};

#[test]
fn test_compress_produces_pipe_separated_line() {
    let d = Dialect::new(DialectConfig::default());
    let out = d.compress("We decided to use GraphQL over REST", None);
    assert!(out.contains('|'));
}

#[test]
fn test_compress_with_metadata_adds_header_line() {
    let d = Dialect::new(DialectConfig::default());
    let meta = CompressMetadata {
        wing: Some("wing_myapp"),
        room: Some("graphql"),
        date: Some("2026-01-15"),
        source_file: Some("chat_001.txt"),
    };
    let out = d.compress("We decided to use GraphQL over REST", Some(&meta));
    let lines: Vec<_> = out.lines().collect();
    assert_eq!(lines.len(), 2); // header + body
    assert!(lines[0].contains("wing_myapp"));
}

#[test]
fn test_compress_ratio_at_least_3x() {
    let d = Dialect::new(DialectConfig::default());
    let input = "We decided to use GraphQL instead of REST because it gives us ".repeat(20);
    let out = d.compress(&input, None);
    assert!(input.len() / out.len() >= 3);
}

#[test]
fn test_compress_includes_decision_flag_for_decided_text() {
    let d = Dialect::new(DialectConfig::default());
    let out = d.compress("We decided to switch from REST to GraphQL", None);
    assert!(out.contains("DECISION"));
}

#[test]
fn test_compress_no_metadata_produces_single_line() {
    let d = Dialect::new(DialectConfig::default());
    let out = d.compress("simple test text here", None);
    assert_eq!(out.lines().count(), 1);
}

#[test]
fn test_compression_ratio_helper() {
    let ratio = Dialect::compression_ratio("a".repeat(300).as_str(), "a".repeat(10).as_str());
    assert!(ratio > 1.0);
}
