use mempalace_core::dialect::flags::detect_flags;

#[test]
fn test_decided_produces_decision_flag() {
    let flags = detect_flags("We decided to use Postgres");
    assert!(flags.contains(&"DECISION".to_string()));
}

#[test]
fn test_chose_produces_decision_flag() {
    let flags = detect_flags("We chose GraphQL over REST");
    assert!(flags.contains(&"DECISION".to_string()));
}

#[test]
fn test_founded_produces_origin_flag() {
    let flags = detect_flags("We founded the company in 2020");
    assert!(flags.contains(&"ORIGIN".to_string()));
}

#[test]
fn test_api_produces_technical_flag() {
    let flags = detect_flags("The API uses REST over HTTP");
    assert!(flags.contains(&"TECHNICAL".to_string()));
}

#[test]
fn test_turning_point_produces_pivot_flag() {
    let flags = detect_flags("This was the turning point for the project");
    assert!(flags.contains(&"PIVOT".to_string()));
}

#[test]
fn test_no_signals_returns_empty() {
    let flags = detect_flags("the sky is blue");
    assert!(flags.is_empty());
}

#[test]
fn test_caps_at_three() {
    let flags = detect_flags(
        "decided chose founded created started born launched first time core fundamental",
    );
    assert!(flags.len() <= 3);
}
