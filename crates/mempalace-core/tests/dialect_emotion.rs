use mempalace_core::dialect::emotion::{detect_emotions, encode_emotions};

#[test]
fn test_detect_decided_maps_to_determ() {
    let codes = detect_emotions("we decided to use GraphQL");
    assert!(codes.contains(&"determ".to_string()));
}

#[test]
fn test_detect_worried_maps_to_anx() {
    let codes = detect_emotions("I am worried this will break");
    assert!(codes.contains(&"anx".to_string()));
}

#[test]
fn test_detect_love_maps_to_love() {
    let codes = detect_emotions("I love Rust");
    assert!(codes.contains(&"love".to_string()));
}

#[test]
fn test_no_signals_returns_empty() {
    let codes = detect_emotions("the quick brown fox jumps");
    assert!(codes.is_empty());
}

#[test]
fn test_detect_caps_at_three() {
    // Text with many emotion signals — should return at most 3
    let codes =
        detect_emotions("decided excited worried happy grateful curious wonder anxious relieved");
    assert!(codes.len() <= 3);
}

#[test]
fn test_encode_emotions_joins_with_plus() {
    let result = encode_emotions(&["vul".to_string(), "joy".to_string()]);
    assert_eq!(result, "vul+joy");
}

#[test]
fn test_encode_emotions_caps_at_three() {
    let result = encode_emotions(&[
        "vul".to_string(),
        "joy".to_string(),
        "fear".to_string(),
        "trust".to_string(),
    ]);
    assert_eq!(result.split('+').count(), 3);
}

#[test]
fn test_encode_empty_returns_empty_string() {
    let result = encode_emotions(&[] as &[&str]);
    assert_eq!(result, "");
}
