use mempalace_core::dialect::topics::{extract_key_sentence, extract_topics};

#[test]
fn test_extract_topics_skips_stopwords() {
    let topics = extract_topics("We decided to use GraphQL instead of REST", 3);
    assert!(!topics.contains(&"the".to_string()));
    assert!(!topics.contains(&"of".to_string()));
    assert!(topics.contains(&"graphql".to_string()) || topics.contains(&"rest".to_string()));
}

#[test]
fn test_extract_key_sentence_prefers_decision_words() {
    let text = "The sky is blue. We decided to migrate auth to Clerk because pricing was better.";
    let sentence = extract_key_sentence(text);
    assert!(
        sentence.to_lowercase().contains("decided")
            || sentence.to_lowercase().contains("because")
    );
}

#[test]
fn test_key_sentence_truncates_at_55_chars() {
    let long = "a ".repeat(100);
    let sentence = extract_key_sentence(&long);
    assert!(sentence.len() <= 55); // 52 chars of content + "..."
}

#[test]
fn test_extract_topics_returns_at_most_max() {
    let topics = extract_topics("GraphQL REST PostgreSQL SurrealDB Axum tokio", 3);
    assert!(topics.len() <= 3);
}

#[test]
fn test_extract_topics_empty_text() {
    let topics = extract_topics("the of is are was", 3);
    assert!(topics.is_empty());
}

#[test]
fn test_extract_key_sentence_empty_text() {
    let sentence = extract_key_sentence("");
    assert_eq!(sentence, "");
}
