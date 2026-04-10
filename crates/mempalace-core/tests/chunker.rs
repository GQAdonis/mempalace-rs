use mempalace_core::normalize::chunker::chunk_exchanges;

#[test]
fn test_chunks_by_exchange_pair() {
    let transcript = "> What is Rust?\nRust is a systems language.\n> Why use it?\nMemory safety.";
    let chunks = chunk_exchanges(transcript);
    assert_eq!(chunks.len(), 2);
    assert!(chunks[0].contains("> What is Rust?"));
    assert!(chunks[0].contains("Rust is a systems language."));
}

#[test]
fn test_falls_back_to_paragraph_chunks_without_markers() {
    let text = "First paragraph.\n\nSecond paragraph.\n\nThird paragraph.";
    let chunks = chunk_exchanges(text);
    assert_eq!(chunks.len(), 3);
}

#[test]
fn test_min_chunk_size_filters_tiny_chunks() {
    let text =
        "> Hi\nHi\n> Ok\nOk\n> Actual content here with substance\nYes this is real content.";
    let chunks = chunk_exchanges(text);
    for chunk in &chunks {
        assert!(chunk.len() >= 30 || chunks.len() == 1);
    }
}

#[test]
fn test_empty_input_returns_empty() {
    assert!(chunk_exchanges("").is_empty());
}

#[test]
fn test_paragraph_fallback_with_single_block() {
    // Single long block with no paragraph breaks — returned as single chunk
    let text = "This is a single long paragraph without any breaks that exceeds the minimum chunk size threshold.";
    let chunks = chunk_exchanges(text);
    assert_eq!(chunks.len(), 1);
}

#[test]
fn test_exchange_chunk_content() {
    // Verify the chunk content format: user turn + AI response joined
    let transcript =
        "> Hello world\nThis is the assistant response.\n> Second question\nSecond answer.";
    let chunks = chunk_exchanges(transcript);
    assert_eq!(chunks.len(), 2);
    assert!(chunks[1].contains("> Second question"));
    assert!(chunks[1].contains("Second answer"));
}
