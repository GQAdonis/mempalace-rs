//! Exchange-pair chunker for MemPalace transcripts.
//!
//! Splits transcripts into (user turn + AI response) chunks.
//! Falls back to paragraph chunking if no `>` markers are found.

const MIN_CHUNK_SIZE: usize = 10;

/// Chunk a transcript into exchange pairs (one user turn + AI response each).
///
/// If the text has ≥3 `>` marker lines, splits by exchange pairs.
/// Otherwise falls back to paragraph-based chunking.
pub fn chunk_exchanges(text: &str) -> Vec<String> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let quote_count = lines.iter().filter(|l| l.trim().starts_with('>')).count();
    if quote_count >= 2 {
        chunk_by_exchange(&lines)
    } else {
        chunk_by_paragraph(text)
    }
}

fn chunk_by_exchange(lines: &[&str]) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.trim().starts_with('>') {
            let user_turn = line.trim().to_string();
            i += 1;
            let mut ai_lines: Vec<&str> = Vec::new();
            while i < lines.len() {
                let next = lines[i];
                if next.trim().starts_with('>') || next.trim().starts_with("---") {
                    break;
                }
                if !next.trim().is_empty() {
                    ai_lines.push(next.trim());
                }
                i += 1;
            }
            let ai_response = ai_lines
                .iter()
                .take(8)
                .cloned()
                .collect::<Vec<_>>()
                .join(" ");
            let content = if ai_response.is_empty() {
                user_turn
            } else {
                format!("{user_turn}\n{ai_response}")
            };
            if content.trim().len() > MIN_CHUNK_SIZE {
                chunks.push(content);
            }
        } else {
            i += 1;
        }
    }
    chunks
}

fn chunk_by_paragraph(text: &str) -> Vec<String> {
    let paragraphs: Vec<&str> = text
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();

    // If no paragraph breaks and content is long, chunk by line groups of 25
    if paragraphs.len() <= 1 && text.matches('\n').count() > 20 {
        let lines: Vec<&str> = text.lines().collect();
        return lines
            .chunks(25)
            .filter_map(|group| {
                let joined = group.join("\n");
                let trimmed = joined.trim().to_string();
                if trimmed.len() > MIN_CHUNK_SIZE {
                    Some(trimmed)
                } else {
                    None
                }
            })
            .collect();
    }

    paragraphs
        .iter()
        .filter(|p| p.len() > MIN_CHUNK_SIZE)
        .map(|p| p.to_string())
        .collect()
}
