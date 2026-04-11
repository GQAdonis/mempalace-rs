//! SurrealDB-backed temporal knowledge graph (same semantics as SQLite `SqliteKnowledgeGraph`).

use async_trait::async_trait;
use mempalace_core::knowledge_graph::{Fact, KgStats, KnowledgeGraphStore};
use serde::Deserialize;
use surrealdb::types::SurrealValue;
use surrealdb::{Surreal, engine::any};

use crate::backend::SurrealBackend;

/// Knowledge graph using the same SurrealDB connection as [`SurrealBackend`] (shared namespace/database).
pub struct SurrealKnowledgeGraph {
    db: Surreal<any::Any>,
}

impl SurrealKnowledgeGraph {
    /// Use the same Surreal handle as `backend` so drawers and KG share one database.
    pub async fn new_for_backend(backend: &SurrealBackend) -> anyhow::Result<Self> {
        let db = backend.surreal();
        let kg = Self { db };
        kg.ensure_kg_meta().await?;
        Ok(kg)
    }

    /// Construct from a cloned Surreal handle (must already use the correct ns/db and schema).
    pub async fn new(db: Surreal<any::Any>) -> anyhow::Result<Self> {
        let kg = Self { db };
        kg.ensure_kg_meta().await?;
        Ok(kg)
    }

    async fn ensure_kg_meta(&self) -> anyhow::Result<()> {
        let mut r = self.db.query("SELECT triple_seq FROM kg_meta:main").await?;
        let rows: Vec<MetaRow> = r.take(0)?;
        if rows.is_empty() {
            self.db
                .query("CREATE kg_meta:main CONTENT { triple_seq: 0, entity_seq: 0 }")
                .await?
                .check()?;
        }
        Ok(())
    }

    async fn next_triple_id(&self) -> anyhow::Result<i64> {
        let mut r = self
            .db
            .query(
                "UPDATE ONLY kg_meta:main SET triple_seq += 1 RETURN AFTER.triple_seq AS seq",
            )
            .await?;
        let rows: Vec<SeqRow> = r.take(0)?;
        rows
            .into_iter()
            .next()
            .and_then(|s| s.seq)
            .ok_or_else(|| anyhow::anyhow!("kg_meta counter missing"))
    }

    async fn ensure_entity(&self, name: &str) -> anyhow::Result<()> {
        let mut r = self
            .db
            .query("SELECT name FROM kg_entity WHERE name = $n LIMIT 1")
            .bind(("n", name.to_string()))
            .await?;
        let existing: Vec<NameRow> = r.take(0)?;
        if existing.is_empty() {
            self.db
                .query("INSERT INTO kg_entity { name: $n, etype: NONE, properties: NONE }")
                .bind(("n", name.to_string()))
                .await?
                .check()?;
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct MetaRow {
    triple_seq: i64,
}

#[derive(Debug, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct SeqRow {
    seq: Option<i64>,
}

#[derive(Debug, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct NameRow {
    name: String,
}

#[derive(Debug, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct TripleRow {
    tid: i64,
    subject: String,
    predicate: String,
    object: String,
    valid_from: Option<String>,
    valid_to: Option<String>,
    confidence: f64,
    source_closet: Option<String>,
    source_file: Option<String>,
}

#[async_trait]
impl KnowledgeGraphStore for SurrealKnowledgeGraph {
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
        self.ensure_entity(subject).await?;
        self.ensure_entity(object).await?;

        let mut r = self
            .db
            .query(
                "SELECT tid FROM kg_triple WHERE subject = $s AND predicate = $p AND object = $o AND valid_to IS NONE LIMIT 1",
            )
            .bind(("s", subject.to_string()))
            .bind(("p", predicate.to_string()))
            .bind(("o", object.to_string()))
            .await?;
        let dup: Vec<TidRow> = r.take(0)?;
        if !dup.is_empty() {
            return Ok(());
        }

        let tid = self.next_triple_id().await?;
        self.db
            .query(
                "INSERT INTO kg_triple {
                    tid: $tid,
                    subject: $s,
                    predicate: $p,
                    object: $o,
                    valid_from: $vf,
                    valid_to: $vt,
                    confidence: $c,
                    source_closet: $sc,
                    source_file: $sf
                }",
            )
            .bind(("tid", tid))
            .bind(("s", subject.to_string()))
            .bind(("p", predicate.to_string()))
            .bind(("o", object.to_string()))
            .bind(("vf", valid_from.map(String::from)))
            .bind(("vt", valid_to.map(String::from)))
            .bind(("c", confidence))
            .bind(("sc", source_closet.map(String::from)))
            .bind(("sf", source_file.map(String::from)))
            .await?
            .check()?;
        Ok(())
    }

    async fn invalidate(
        &self,
        subject: &str,
        predicate: &str,
        object: &str,
        ended: Option<&str>,
    ) -> anyhow::Result<()> {
        self.db
            .query(
                "UPDATE kg_triple SET valid_to = $e WHERE subject = $s AND predicate = $p AND object = $o AND valid_to IS NONE",
            )
            .bind(("s", subject.to_string()))
            .bind(("p", predicate.to_string()))
            .bind(("o", object.to_string()))
            .bind(("e", ended.map(String::from)))
            .await?
            .check()?;
        Ok(())
    }

    async fn query_entity(
        &self,
        name: &str,
        as_of: Option<&str>,
        direction: &str,
    ) -> anyhow::Result<Vec<Fact>> {
        let where_entity = match direction {
            "incoming" => "object = $name",
            "both" => "(subject = $name OR object = $name)",
            _ => "subject = $name",
        };

        let sql = match as_of {
            Some(_) => format!(
                "SELECT tid, subject, predicate, object, valid_from, valid_to, confidence, source_closet, source_file \
                 FROM kg_triple WHERE {where_entity} \
                 AND (valid_from IS NONE OR valid_from <= $asof) \
                 AND (valid_to IS NONE OR valid_to > $asof) \
                 ORDER BY valid_from ASC"
            ),
            None => format!(
                "SELECT tid, subject, predicate, object, valid_from, valid_to, confidence, source_closet, source_file \
                 FROM kg_triple WHERE {where_entity} ORDER BY valid_from ASC"
            ),
        };

        let mut q = self.db.query(&sql).bind(("name", name.to_string()));
        if let Some(d) = as_of {
            q = q.bind(("asof", d.to_string()));
        }
        let mut response = q.await?;
        let rows: Vec<TripleRow> = response.take(0)?;
        let facts = rows
            .into_iter()
            .map(|r| fact_from_row(r, as_of))
            .collect();
        Ok(facts)
    }

    async fn timeline(&self, entity: Option<&str>) -> anyhow::Result<Vec<Fact>> {
        let mut response = if let Some(name) = entity {
            self.db
                .query(
                    "SELECT tid, subject, predicate, object, valid_from, valid_to, confidence, source_closet, source_file \
                     FROM kg_triple WHERE subject = $n OR object = $n ORDER BY valid_from ASC",
                )
                .bind(("n", name.to_string()))
                .await?
        } else {
            self.db
                .query(
                    "SELECT tid, subject, predicate, object, valid_from, valid_to, confidence, source_closet, source_file \
                     FROM kg_triple ORDER BY valid_from ASC",
                )
                .await?
        };
        let rows: Vec<TripleRow> = response.take(0)?;
        Ok(rows.into_iter().map(|r| fact_from_row(r, None)).collect())
    }

    async fn stats(&self) -> anyhow::Result<KgStats> {
        let mut r = self
            .db
            .query("SELECT count() AS count FROM kg_entity GROUP ALL")
            .await?;
        let ent: Option<CountRow> = r.take(0)?;
        let entities = ent.map(|x| x.count).unwrap_or(0);

        let mut r = self
            .db
            .query("SELECT count() AS count FROM kg_triple GROUP ALL")
            .await?;
        let tri: Option<CountRow> = r.take(0)?;
        let triples = tri.map(|x| x.count).unwrap_or(0);

        let mut r = self
            .db
            .query("SELECT predicate FROM kg_triple GROUP BY predicate ORDER BY predicate")
            .await?;
        let pred_rows: Vec<PredicateRow> = r.take(0)?;
        let predicates = pred_rows.into_iter().map(|p| p.predicate).collect();

        Ok(KgStats {
            entities,
            triples,
            predicates,
        })
    }
}

#[derive(Debug, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct TidRow {
    tid: i64,
}

#[derive(Debug, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct CountRow {
    count: usize,
}

#[derive(Debug, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct PredicateRow {
    predicate: String,
}

fn fact_from_row(r: TripleRow, as_of: Option<&str>) -> Fact {
    let current = match as_of {
        Some(d) => match r.valid_to.as_deref() {
            None => true,
            Some(vt) => vt > d,
        },
        None => r.valid_to.is_none(),
    };
    Fact {
        id: r.tid,
        subject: r.subject,
        predicate: r.predicate,
        object: r.object,
        valid_from: r.valid_from,
        valid_to: r.valid_to,
        confidence: r.confidence,
        source_closet: r.source_closet,
        source_file: r.source_file,
        current,
    }
}
