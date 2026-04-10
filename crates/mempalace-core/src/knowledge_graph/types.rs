/// A single fact in the knowledge graph.
#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    pub id: i64,
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub valid_from: Option<String>,
    pub valid_to: Option<String>,
    pub confidence: f64,
    pub source_closet: Option<String>,
    pub source_file: Option<String>,
    /// True if valid_to IS NULL (fact is currently active).
    pub current: bool,
}

/// Aggregate statistics about the knowledge graph.
#[derive(Debug, Clone)]
pub struct KgStats {
    pub entities: usize,
    pub triples: usize,
    pub predicates: Vec<String>,
}
