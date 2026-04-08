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
use surrealdb::{Surreal, engine::local::Mem, sql::Thing};

use crate::schema::SCHEMA_SQL;

// ── Internal record type for SurrealDB ────────────────────────────────────────

#[derive(Debug, Serialize, Deserialize)]
struct DrawerRecord {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<Thing>,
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
    db: Surreal<surrealdb::engine::local::Db>,
}

impl SurrealBackend {
    /// Connect to an in-memory SurrealDB instance (for unit tests).
    pub async fn connect_memory(ns: &str, db_name: &str) -> anyhow::Result<Self> {
        let db = Surreal::new::<Mem>(()).await?;
        db.use_ns(ns).use_db(db_name).await?;
        db.query(SCHEMA_SQL).await?;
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
        // Build query dynamically based on filter
        let mut conditions = vec!["1 = 1".to_string()];
        if let Some(wing) = &filter.wing {
            conditions.push(format!("wing = '{wing}'"));
        }
        if let Some(room) = &filter.room {
            conditions.push(format!("room = '{room}'"));
        }
        if let Some(hall) = &filter.hall {
            conditions.push(format!("hall = '{hall}'"));
        }
        let where_clause = conditions.join(" AND ");
        let sql = format!(
            "SELECT *, meta::id(id) AS drawer_id FROM drawers WHERE {where_clause} LIMIT {limit}"
        );

        #[derive(Debug, Deserialize)]
        struct Row {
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

        let mut response = self.db.query(sql).await?;
        let rows: Vec<Row> = response.take(0)?;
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
        let mut conditions = vec![];
        if let Some(wing) = &filter.wing {
            conditions.push(format!("wing = '{wing}'"));
        }
        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", conditions.join(" AND "))
        };

        let embedding_json = serde_json::to_string(query_embedding)?;
        let sql = format!(
            "SELECT *, meta::id(id) AS drawer_id, \
             vector::similarity::cosine(embedding, {embedding_json}) AS score \
             FROM drawers {where_clause} \
             ORDER BY score DESC LIMIT {n}"
        );

        #[derive(Debug, Deserialize)]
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

        let mut response = self.db.query(sql).await?;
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
        let hash = content_hash.to_owned();
        let mut response = self
            .db
            .query("SELECT count() AS count FROM drawers WHERE content_hash = $hash GROUP ALL")
            .bind(("hash", hash))
            .await?;

        #[derive(Debug, Deserialize)]
        struct CountRow {
            count: usize,
        }

        let row: Option<CountRow> = response.take(0)?;
        Ok(row.map(|r| r.count).unwrap_or(0) > 0)
    }

    async fn list_wings(&self) -> anyhow::Result<Vec<WingStats>> {
        let mut response = self
            .db
            .query("SELECT wing, count() AS count FROM drawers GROUP BY wing ORDER BY wing")
            .await?;

        #[derive(Debug, Deserialize)]
        struct WingRow {
            wing: String,
            count: usize,
        }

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

        #[derive(Debug, Deserialize)]
        struct CountRow {
            count: usize,
        }

        let row: Option<CountRow> = response.take(0)?;
        Ok(row.map(|r| r.count).unwrap_or(0))
    }
}
