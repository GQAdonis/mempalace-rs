//! SurrealDB-backed StorageBackend implementation.

use anyhow::Context;
use async_trait::async_trait;
use hex;
use mempalace_core::storage::{
    StorageBackend,
    types::{Drawer, DrawerFilter, DrawerHit, RoomStats, WingStats},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use surrealdb::{Surreal, engine::any};
use surrealdb::types::{RecordId, SurrealValue};

use crate::schema::{SCHEMA_SQL, VECTOR_INDEX_SQL};

// ── Module-level result structs (must be at module level for #[derive(SurrealValue)]) ─

#[derive(Debug, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct ListRow {
    drawer_id: String,
    content: String,
    wing: String,
    room: String,
    hall: String,
    source_file: Option<String>,
    date: Option<String>,
    importance: f32,
    embedding: Option<Vec<f32>>,
}

#[derive(Debug, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct SearchRow {
    drawer_id: String,
    content: String,
    wing: String,
    room: String,
    hall: String,
    source_file: Option<String>,
    date: Option<String>,
    importance: f32,
    embedding: Option<Vec<f32>>,
    score: Option<f32>,
}

#[derive(Debug, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct WingRow {
    wing: String,
    count: usize,
}

#[derive(Debug, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct CountRow {
    count: usize,
}

// ── Internal record type for SurrealDB ────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize, SurrealValue)]
#[surreal(crate = "surrealdb::types")]
struct DrawerRecord {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<RecordId>,
    content: String,
    wing: String,
    room: String,
    hall: String,
    source_file: Option<String>,
    date: Option<String>,
    importance: f32,
    embedding: Option<Vec<f32>>,
    content_hash: Option<String>,
}

impl DrawerRecord {
    fn into_drawer(self, id: String) -> Drawer {
        Drawer {
            id,
            content: self.content,
            wing: self.wing,
            room: self.room,
            hall: self.hall,
            source_file: self.source_file,
            date: self.date,
            importance: self.importance,
            embedding: self.embedding,
        }
    }
}

impl From<Drawer> for DrawerRecord {
    fn from(d: Drawer) -> Self {
        // SHA-256 of the raw content — used by check_duplicate() to detect verbatim re-ingest.
        // Computed here because Drawer (from mempalace-core) does not carry a content_hash field.
        let content_hash = Some(hex::encode(Sha256::digest(d.content.as_bytes())));
        Self {
            id: None,
            content: d.content,
            wing: d.wing,
            room: d.room,
            hall: d.hall,
            source_file: d.source_file,
            date: d.date,
            importance: d.importance,
            embedding: d.embedding,
            content_hash,
        }
    }
}

// ── Backend ────────────────────────────────────────────────────────────────────

pub struct SurrealBackend {
    db: Surreal<any::Any>,
}

impl SurrealBackend {
    /// Share the underlying Surreal handle (e.g. for [`crate::SurrealKnowledgeGraph`] on the same ns/db).
    #[must_use]
    pub fn surreal(&self) -> Surreal<any::Any> {
        self.db.clone()
    }

    /// Connect to an in-memory SurrealDB instance (for unit tests).
    pub async fn connect_memory(ns: &str, db_name: &str) -> anyhow::Result<Self> {
        let db = any::connect("mem://").await?;
        db.use_ns(ns).use_db(db_name).await?;
        db.query(SCHEMA_SQL).await?.check()?;
        Ok(Self { db })
    }

    /// Connect to a SurrealDB WebSocket server (for production / integration tests).
    pub async fn connect_ws(url: &str, ns: &str, db_name: &str) -> anyhow::Result<Self> {
        let db = any::connect(url).await?;
        db.use_ns(ns).use_db(db_name).await?;
        db.query(SCHEMA_SQL).await?.check()?;
        db.query(VECTOR_INDEX_SQL).await?.check()?;
        Ok(Self { db })
    }
}

#[async_trait]
impl StorageBackend for SurrealBackend {
    async fn add_drawer(&self, drawer: Drawer) -> anyhow::Result<String> {
        let id = drawer.id.clone();
        let record = DrawerRecord::from(drawer);
        self.db
            .create::<Option<DrawerRecord>>(("drawers", id.as_str()))
            .content(record)
            .await
            .context("failed to create drawer")?;
        Ok(id)
    }

    async fn delete_drawer(&self, id: &str) -> anyhow::Result<()> {
        self.db
            .delete::<Option<DrawerRecord>>(("drawers", id))
            .await
            .context("failed to delete drawer")?;
        Ok(())
    }

    async fn get_drawer(&self, id: &str) -> anyhow::Result<Option<Drawer>> {
        let record: Option<DrawerRecord> = self
            .db
            .select(("drawers", id))
            .await
            .context("failed to get drawer")?;
        Ok(record.map(|r| r.into_drawer(id.to_string())))
    }

    async fn list_drawers(
        &self,
        filter: DrawerFilter,
        limit: usize,
    ) -> anyhow::Result<Vec<Drawer>> {
        // Build query dynamically based on filter using bound parameters
        let mut conditions: Vec<String> = Vec::new();
        let mut params: HashMap<&str, String> = HashMap::new();

        if let Some(w) = &filter.wing {
            conditions.push("wing = $wing".to_string());
            params.insert("wing", w.clone());
        }
        if let Some(r) = &filter.room {
            conditions.push("room = $room".to_string());
            params.insert("room", r.clone());
        }
        if let Some(h) = &filter.hall {
            conditions.push("hall = $hall".to_string());
            params.insert("hall", h.clone());
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", conditions.join(" AND "))
        };

        let sql = format!(
            "SELECT *, meta::id(id) AS drawer_id FROM drawers{where_clause} ORDER BY importance DESC LIMIT $limit"
        );

        let mut query = self.db.query(sql).bind(("limit", limit));
        for (k, v) in params {
            query = query.bind((k, v));
        }
        let mut response = query.await?;
        let rows: Vec<ListRow> = response.take(0)?;
        Ok(rows
            .into_iter()
            .map(|r| Drawer {
                id: r.drawer_id,
                content: r.content,
                wing: r.wing,
                room: r.room,
                hall: r.hall,
                source_file: r.source_file,
                date: r.date,
                importance: r.importance,
                embedding: r.embedding,
            })
            .collect())
    }

    async fn search_drawers(
        &self,
        query_embedding: &[f32],
        filter: DrawerFilter,
        n: usize,
    ) -> anyhow::Result<Vec<DrawerHit>> {
        // Vector search using cosine similarity fallback
        let query_vec: Vec<f32> = query_embedding.to_vec();

        let sql = if filter.wing.is_some() {
            "SELECT *, meta::id(id) AS drawer_id, \
             vector::similarity::cosine(embedding, $qvec) AS score \
             FROM drawers WHERE $qvec IS NOT NONE AND wing = $wing \
             ORDER BY score DESC LIMIT $limit"
        } else {
            "SELECT *, meta::id(id) AS drawer_id, \
             vector::similarity::cosine(embedding, $qvec) AS score \
             FROM drawers WHERE $qvec IS NOT NONE \
             ORDER BY score DESC LIMIT $limit"
        };

        let mut query = self.db.query(sql).bind(("qvec", query_vec)).bind(("limit", n));
        if let Some(w) = filter.wing {
            query = query.bind(("wing", w));
        }
        let mut response = query.await?;
        let rows: Vec<SearchRow> = response.take(0)?;
        Ok(rows
            .into_iter()
            .filter_map(|r| {
                let similarity = r.score.unwrap_or(0.0);
                if similarity.is_nan() {
                    return None;
                }
                Some(DrawerHit {
                    drawer: Drawer {
                        id: r.drawer_id,
                        content: r.content,
                        wing: r.wing,
                        room: r.room,
                        hall: r.hall,
                        source_file: r.source_file,
                        date: r.date,
                        importance: r.importance,
                        embedding: r.embedding,
                    },
                    similarity,
                })
            })
            .collect())
    }

    async fn check_duplicate(&self, content_hash: &str) -> anyhow::Result<bool> {
        let mut response = self
            .db
            .query("SELECT count() AS count FROM drawers WHERE content_hash = $hash GROUP ALL")
            .bind(("hash", String::from(content_hash)))
            .await?;

        let row: Option<CountRow> = response.take(0)?;
        Ok(row.map(|r| r.count).unwrap_or(0) > 0)
    }

    async fn list_wings(&self) -> anyhow::Result<Vec<WingStats>> {
        let mut response = self
            .db
            .query("SELECT wing, count() AS count FROM drawers GROUP BY wing ORDER BY wing")
            .await?;

        let rows: Vec<WingRow> = response.take(0)?;
        Ok(rows
            .into_iter()
            .map(|r| WingStats {
                name: r.wing,
                count: r.count,
            })
            .collect())
    }

    async fn list_rooms(&self, wing: Option<&str>) -> anyhow::Result<Vec<RoomStats>> {
        let rows: Vec<serde_json::Value> = if let Some(w) = wing {
            let wing_owned = w.to_owned();
            let mut r = self
                .db
                .query("SELECT room, wing, count() AS count FROM drawers WHERE wing = $wing GROUP BY room, wing ORDER BY wing, room")
                .bind(("wing", wing_owned))
                .await?;
            r.take(0)?
        } else {
            let mut r = self
                .db
                .query("SELECT room, wing, count() AS count FROM drawers GROUP BY room, wing ORDER BY wing, room")
                .await?;
            r.take(0)?
        };

        Ok(rows
            .into_iter()
            .filter_map(|v| {
                Some(RoomStats {
                    name: v.get("room")?.as_str()?.to_string(),
                    wing: v.get("wing")?.as_str()?.to_string(),
                    count: v.get("count")?.as_u64()? as usize,
                })
            })
            .collect())
    }

    async fn drawer_count(&self) -> anyhow::Result<usize> {
        let mut response = self
            .db
            .query("SELECT count() FROM drawers GROUP ALL")
            .await?;

        let row: Option<CountRow> = response.take(0)?;
        Ok(row.map(|r| r.count).unwrap_or(0))
    }
}
