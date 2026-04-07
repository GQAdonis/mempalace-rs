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
    assert!(
        output.contains('>'),
        "Slack output should contain > markers"
    );
}

#[test]
fn test_empty_input_returns_empty() {
    assert_eq!(normalize_content("", None), "");
}

#[test]
fn test_claude_ai_json_normalizes() {
    let json = r#"[{"role":"user","content":"Hello"},{"role":"assistant","content":"Hi there"}]"#;
    let output = normalize_content(json, Some("json"));
    assert!(output.contains('>'));
}
