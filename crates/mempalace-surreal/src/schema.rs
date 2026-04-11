//! SurrealDB schema definitions for the drawers table.

/// Schema SQL to run at connection time.
pub const SCHEMA_SQL: &str = r#"
DEFINE TABLE IF NOT EXISTS drawers SCHEMAFULL;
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

DEFINE TABLE IF NOT EXISTS kg_entity SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS name ON TABLE kg_entity TYPE string;
DEFINE FIELD IF NOT EXISTS etype ON TABLE kg_entity TYPE option<string>;
DEFINE FIELD IF NOT EXISTS properties ON TABLE kg_entity TYPE option<string>;
DEFINE INDEX IF NOT EXISTS kg_entity_name ON TABLE kg_entity FIELDS name UNIQUE;

DEFINE TABLE IF NOT EXISTS kg_triple SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS tid ON TABLE kg_triple TYPE int;
DEFINE FIELD IF NOT EXISTS subject ON TABLE kg_triple TYPE string;
DEFINE FIELD IF NOT EXISTS predicate ON TABLE kg_triple TYPE string;
DEFINE FIELD IF NOT EXISTS object ON TABLE kg_triple TYPE string;
DEFINE FIELD IF NOT EXISTS valid_from ON TABLE kg_triple TYPE option<string>;
DEFINE FIELD IF NOT EXISTS valid_to ON TABLE kg_triple TYPE option<string>;
DEFINE FIELD IF NOT EXISTS confidence ON TABLE kg_triple TYPE float;
DEFINE FIELD IF NOT EXISTS source_closet ON TABLE kg_triple TYPE option<string>;
DEFINE FIELD IF NOT EXISTS source_file ON TABLE kg_triple TYPE option<string>;
DEFINE INDEX IF NOT EXISTS kg_triple_subj ON TABLE kg_triple FIELDS subject;
DEFINE INDEX IF NOT EXISTS kg_triple_obj ON TABLE kg_triple FIELDS object;
DEFINE INDEX IF NOT EXISTS kg_triple_valid_to ON TABLE kg_triple FIELDS valid_to;

DEFINE TABLE IF NOT EXISTS kg_meta SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS triple_seq ON TABLE kg_meta TYPE int;
DEFINE FIELD IF NOT EXISTS entity_seq ON TABLE kg_meta TYPE int;
"#;

/// HNSW vector index (only supported in SurrealDB server mode ≥2.x with vector feature).
pub const VECTOR_INDEX_SQL: &str = r#"
DEFINE INDEX IF NOT EXISTS drawer_embedding_idx
    ON TABLE drawers FIELDS embedding
    HNSW DIMENSION 384 DIST COSINE;
"#;
