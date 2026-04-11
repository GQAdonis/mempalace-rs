//! Temporal knowledge graph backed by SQLite (`rusqlite`).

use async_trait::async_trait;
use rusqlite::{Connection, params};
use std::sync::Mutex;

use super::store::KnowledgeGraphStore;
use super::types::{Fact, KgStats};

/// Temporal entity-relationship graph backed by SQLite.
/// Mirrors the Python MemPalace `KnowledgeGraph` with two tables:
///   - `entities` (id, name, type, properties)
///   - `triples`  (subject, predicate, object, valid_from, valid_to, confidence, source_closet, source_file)
pub struct SqliteKnowledgeGraph {
    conn: Mutex<Connection>,
}

impl SqliteKnowledgeGraph {
    /// Create an in-memory knowledge graph (for tests and embedded use).
    pub fn new_in_memory() -> anyhow::Result<Self> {
        let conn = Connection::open_in_memory()?;
        let kg = Self { conn: Mutex::new(conn) };
        kg.init_schema()?;
        Ok(kg)
    }

    /// Create a persistent knowledge graph at the given SQLite path.
    pub fn open(path: &str) -> anyhow::Result<Self> {
        let conn = Connection::open(path)?;
        let kg = Self { conn: Mutex::new(conn) };
        kg.init_schema()?;
        Ok(kg)
    }

    fn init_schema(&self) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS entities (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                name       TEXT    NOT NULL UNIQUE,
                etype      TEXT,
                properties TEXT
            );

            CREATE TABLE IF NOT EXISTS triples (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                subject        TEXT    NOT NULL,
                predicate      TEXT    NOT NULL,
                object         TEXT    NOT NULL,
                valid_from     TEXT,
                valid_to       TEXT,
                confidence     REAL    NOT NULL DEFAULT 1.0,
                source_closet  TEXT,
                source_file    TEXT
            );

            CREATE INDEX IF NOT EXISTS triples_subject_idx  ON triples(subject);
            CREATE INDEX IF NOT EXISTS triples_object_idx   ON triples(object);
            CREATE INDEX IF NOT EXISTS triples_valid_to_idx ON triples(valid_to);
        ",
        )?;
        Ok(())
    }

    /// Add or update an entity. If the entity already exists, the call is a no-op.
    pub fn add_entity(&self, name: &str, etype: Option<&str>, properties: Option<&str>) -> anyhow::Result<i64> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR IGNORE INTO entities (name, etype, properties) VALUES (?1, ?2, ?3)",
            params![name, etype, properties],
        )?;
        let id: i64 = conn.query_row("SELECT id FROM entities WHERE name = ?1", params![name], |r| r.get(0))?;
        Ok(id)
    }
}

#[async_trait]
impl KnowledgeGraphStore for SqliteKnowledgeGraph {
    async fn add_triple(
        &self,
        subject: &str,
        predicate: &str,
        object: &str,
        valid_from: Option<&str>,
        valid_to: Option<&str>,
        confidence: f64,
        source_closet: Option<&str>,
        source_file: Option<&str>,
    ) -> anyhow::Result<()> {
        self.add_entity(subject, None, None)?;
        self.add_entity(object, None, None)?;

        let conn = self.conn.lock().unwrap();
        let exists: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM triples WHERE subject = ?1 AND predicate = ?2 AND object = ?3 AND valid_to IS NULL",
                params![subject, predicate, object],
                |r| r.get::<_, i64>(0),
            )
            .map(|c| c > 0)?;

        if !exists {
            conn.execute(
                "INSERT INTO triples (subject, predicate, object, valid_from, valid_to, confidence, source_closet, source_file)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    subject,
                    predicate,
                    object,
                    valid_from,
                    valid_to,
                    confidence,
                    source_closet,
                    source_file
                ],
            )?;
        }
        Ok(())
    }

    async fn invalidate(
        &self,
        subject: &str,
        predicate: &str,
        object: &str,
        ended: Option<&str>,
    ) -> anyhow::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE triples SET valid_to = ?4 WHERE subject = ?1 AND predicate = ?2 AND object = ?3 AND valid_to IS NULL",
            params![subject, predicate, object, ended],
        )?;
        Ok(())
    }

    async fn query_entity(
        &self,
        name: &str,
        as_of: Option<&str>,
        direction: &str,
    ) -> anyhow::Result<Vec<Fact>> {
        let conn = self.conn.lock().unwrap();

        let where_entity = match direction {
            "incoming" => "object = ?1".to_string(),
            "both" => "(subject = ?1 OR object = ?1)".to_string(),
            _ => "subject = ?1".to_string(),
        };

        let where_time = match as_of {
            Some(_) => " AND (valid_from IS NULL OR valid_from <= ?2) AND (valid_to IS NULL OR valid_to > ?2)",
            None => "",
        };

        let sql = format!(
            "SELECT id, subject, predicate, object, valid_from, valid_to, confidence, source_closet, source_file
             FROM triples WHERE {where_entity}{where_time} ORDER BY valid_from ASC"
        );

        let mut stmt = conn.prepare(&sql)?;
        let rows = if let Some(date) = as_of {
            stmt
                .query_map(params![name, date], |r| Ok(row_to_fact(r, date)))?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt
                .query_map(params![name], |r| Ok(row_to_fact_no_date(r)))?
                .collect::<Result<Vec<_>, _>>()?
        };

        Ok(rows)
    }

    async fn timeline(&self, entity: Option<&str>) -> anyhow::Result<Vec<Fact>> {
        let conn = self.conn.lock().unwrap();
        let rows = if let Some(name) = entity {
            let mut stmt = conn.prepare(
                "SELECT id, subject, predicate, object, valid_from, valid_to, confidence, source_closet, source_file
                 FROM triples WHERE subject = ?1 OR object = ?1 ORDER BY valid_from ASC",
            )?;
            stmt
                .query_map(params![name], |r| Ok(row_to_fact_no_date(r)))?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, subject, predicate, object, valid_from, valid_to, confidence, source_closet, source_file
                 FROM triples ORDER BY valid_from ASC",
            )?;
            stmt
                .query_map([], |r| Ok(row_to_fact_no_date(r)))?
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    async fn stats(&self) -> anyhow::Result<KgStats> {
        let conn = self.conn.lock().unwrap();
        let entities: usize = conn
            .query_row("SELECT COUNT(*) FROM entities", [], |r| r.get::<_, i64>(0))
            .map(|n| n as usize)?;
        let triples: usize = conn
            .query_row("SELECT COUNT(*) FROM triples", [], |r| r.get::<_, i64>(0))
            .map(|n| n as usize)?;
        let predicates: Vec<String> = {
            let mut stmt = conn.prepare("SELECT DISTINCT predicate FROM triples ORDER BY predicate")?;
            stmt.query_map([], |r| r.get(0))?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(KgStats {
            entities,
            triples,
            predicates,
        })
    }
}

fn row_to_fact(r: &rusqlite::Row<'_>, as_of: &str) -> Fact {
    let valid_to: Option<String> = r.get(5).unwrap_or(None);
    let current = valid_to.as_deref().is_none_or(|vt| vt > as_of);
    Fact {
        id: r.get(0).unwrap_or(0),
        subject: r.get(1).unwrap_or_default(),
        predicate: r.get(2).unwrap_or_default(),
        object: r.get(3).unwrap_or_default(),
        valid_from: r.get(4).unwrap_or(None),
        valid_to,
        confidence: r.get(6).unwrap_or(1.0),
        source_closet: r.get(7).unwrap_or(None),
        source_file: r.get(8).unwrap_or(None),
        current,
    }
}

fn row_to_fact_no_date(r: &rusqlite::Row<'_>) -> Fact {
    let valid_to: Option<String> = r.get(5).unwrap_or(None);
    let current = valid_to.is_none();
    Fact {
        id: r.get(0).unwrap_or(0),
        subject: r.get(1).unwrap_or_default(),
        predicate: r.get(2).unwrap_or_default(),
        object: r.get(3).unwrap_or_default(),
        valid_from: r.get(4).unwrap_or(None),
        valid_to,
        confidence: r.get(6).unwrap_or(1.0),
        source_closet: r.get(7).unwrap_or(None),
        source_file: r.get(8).unwrap_or(None),
        current,
    }
}
