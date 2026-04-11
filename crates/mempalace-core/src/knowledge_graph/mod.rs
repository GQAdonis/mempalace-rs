//! Temporal knowledge graph: shared types and [`KnowledgeGraphStore`].
//!
//! - **SQLite** ([`SqliteKnowledgeGraph`]): enable crate feature `kg-sqlite` (`rusqlite`).
//! - **SurrealDB**: see `mempalace_surreal::SurrealKnowledgeGraph`.

pub mod store;
pub mod types;

#[cfg(feature = "kg-sqlite")]
pub mod sqlite;

pub use store::KnowledgeGraphStore;
pub use types::{Fact, KgStats};

#[cfg(feature = "kg-sqlite")]
pub use sqlite::SqliteKnowledgeGraph;

#[cfg(feature = "kg-sqlite")]
/// Backwards-compatible alias for [`SqliteKnowledgeGraph`].
pub type KnowledgeGraph = SqliteKnowledgeGraph;
