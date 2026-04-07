use mempalace_core::config::MempalaceConfig;

#[test]
fn test_default_palace_path_is_under_home() {
    let cfg = MempalaceConfig::default();
    assert!(cfg.palace_path.to_string_lossy().contains(".mempalace"));
}

#[test]
fn test_from_json_roundtrip() {
    let json = r#"{"palace_path":"/tmp/palace","collection_name":"test","people_map":{"Alice":"ALC"},"reranker":"passthrough"}"#;
    let cfg: MempalaceConfig = serde_json::from_str(json).unwrap();
    assert_eq!(cfg.collection_name, "test");
    assert_eq!(cfg.people_map.get("Alice").map(String::as_str), Some("ALC"));
}

#[test]
fn test_default_reranker_is_passthrough() {
    let cfg = MempalaceConfig::default();
    assert_eq!(
        cfg.reranker,
        mempalace_core::config::RerankerKind::Passthrough
    );
}

#[test]
fn test_reranker_kind_serde() {
    let json = r#"{"reranker":"rrf"}"#;
    // partial deserialization with defaults
    let cfg: MempalaceConfig = serde_json::from_str(json).unwrap();
    assert_eq!(cfg.reranker, mempalace_core::config::RerankerKind::Rrf);
}
