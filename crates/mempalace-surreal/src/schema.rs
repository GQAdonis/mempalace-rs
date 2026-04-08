//! SurrealDB schema definitions for the drawers table.

/// Schema SQL to run at connection time.
pub const SCHEMA_SQL: &str = r#"
DEFINE TABLE IF NOT EXISTS drawers SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS id           ON TABLE drawers TYPE record;
DEFINE FIELD IF NOT EXISTS content      ON TABLE drawers TYPE string;
DEFINE FIELD IF NOT EXISTS wing         ON TABLE drawers TYPE string;
DEFINE FIELD IF NOT EXISTS room         ON TABLE drawers TYPE string;
DEFINE FIELD IF NOT EXISTS hall         ON TABLE drawers TYPE string;
DEFINE FIELD IF NOT EXISTS source_file  ON TABLE drawers TYPE option<string>;
DEFINE FIELD IF NOT EXISTS date         ON TABLE drawers TYPE option<string>;
DEFINE FIELD IF NOT EXISTS importance   ON TABLE drawers TYPE float;
DEFINE FIELD IF NOT EXISTS embedding    ON TABLE drawers TYPE option<array<float>>;
DEFINE FIELD IF NOT EXISTS content_hash ON TABLE drawers TYPE option<string>;
DEFINE INDEX IF NOT EXISTS drawer_wing_idx         ON TABLE drawers FIELDS wing;
DEFINE INDEX IF NOT EXISTS drawer_room_idx         ON TABLE drawers FIELDS room;
DEFINE INDEX IF NOT EXISTS drawer_hall_idx         ON TABLE drawers FIELDS hall;
DEFINE INDEX IF NOT EXISTS drawer_content_hash_idx ON TABLE drawers FIELDS content_hash;
"#;

/// HNSW vector index (only supported in SurrealDB server mode ≥2.x with vector feature).
pub const VECTOR_INDEX_SQL: &str = r#"
DEFINE INDEX IF NOT EXISTS drawer_embedding_idx
    ON TABLE drawers FIELDS embedding
    HNSW DIMENSION 384 DIST COSINE;
"#;
