-- Enable pgvector
CREATE EXTENSION IF NOT EXISTS vector;

-- ── Drawers table ─────────────────────────────────────────────────────────────
-- Mirrors the SurrealDB drawers collection.
-- embedding dimension must match the model used (e.g. 1536 for text-embedding-3-small,
-- 768 for nomic-embed-text, 384 for all-MiniLM-L6-v2).
-- Change the dimension here and in Rust code together.
CREATE TABLE IF NOT EXISTS drawers (
    id           TEXT        PRIMARY KEY,
    content      TEXT        NOT NULL,
    wing         TEXT        NOT NULL DEFAULT 'wing_general',
    room         TEXT        NOT NULL DEFAULT 'general',
    hall         TEXT        NOT NULL DEFAULT 'hall_facts',
    source_file  TEXT,
    date         TEXT,
    importance   REAL        NOT NULL DEFAULT 3.0,
    embedding    vector(384),          -- dimension matches embedding model
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- IVFFlat index for approximate nearest-neighbour search.
-- lists = sqrt(row_count) is a good starting point; tune after initial load.
-- Rebuild with REINDEX after bulk inserts.
CREATE INDEX IF NOT EXISTS drawers_embedding_idx
    ON drawers
    USING ivfflat (embedding vector_cosine_ops)
    WITH (lists = 100);

CREATE INDEX IF NOT EXISTS drawers_wing_idx  ON drawers (wing);
CREATE INDEX IF NOT EXISTS drawers_room_idx  ON drawers (room);
CREATE INDEX IF NOT EXISTS drawers_hall_idx  ON drawers (hall);

-- ── Knowledge graph: entities ─────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS kg_entities (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    entity_type TEXT NOT NULL DEFAULT 'unknown',
    properties  JSONB        DEFAULT '{}',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ── Knowledge graph: triples ──────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS kg_triples (
    id             TEXT    PRIMARY KEY,
    subject        TEXT    NOT NULL REFERENCES kg_entities(id),
    predicate      TEXT    NOT NULL,
    object         TEXT    NOT NULL REFERENCES kg_entities(id),
    valid_from     DATE,
    valid_to       DATE,
    confidence     REAL    NOT NULL DEFAULT 1.0,
    source_closet  TEXT,
    source_file    TEXT,
    extracted_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS kg_triples_subject_idx   ON kg_triples (subject);
CREATE INDEX IF NOT EXISTS kg_triples_object_idx    ON kg_triples (object);
CREATE INDEX IF NOT EXISTS kg_triples_predicate_idx ON kg_triples (predicate);
CREATE INDEX IF NOT EXISTS kg_triples_valid_idx     ON kg_triples (valid_from, valid_to);
-- Index for current-facts queries (valid_to IS NULL)
CREATE INDEX IF NOT EXISTS kg_triples_current_idx   ON kg_triples (subject) WHERE valid_to IS NULL;

-- ── Agent diaries ─────────────────────────────────────────────────────────────
CREATE TABLE IF NOT EXISTS agent_diaries (
    id         BIGSERIAL   PRIMARY KEY,
    agent_id   TEXT        NOT NULL,
    entry      TEXT        NOT NULL,   -- AAAK-compressed diary entry
    written_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS agent_diaries_agent_idx ON agent_diaries (agent_id, written_at DESC);
