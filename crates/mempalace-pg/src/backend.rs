use anyhow::Context;
use async_trait::async_trait;
use mempalace_core::storage::{
    StorageBackend,
    types::{Drawer, DrawerFilter, DrawerHit, RoomStats, WingStats},
};
use pgvector::Vector;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

pub struct PgBackend {
    pool: PgPool,
}

impl PgBackend {
    pub async fn connect(database_url: &str) -> anyhow::Result<Self> {
        let pool = PgPool::connect(database_url).await
            .context("failed to connect to PostgreSQL")?;
        let backend = Self { pool };
        backend.init_schema().await?;
        Ok(backend)
    }

    async fn init_schema(&self) -> anyhow::Result<()> {
        sqlx::query("CREATE EXTENSION IF NOT EXISTS vector")
            .execute(&self.pool).await?;
        sqlx::query("
            CREATE TABLE IF NOT EXISTS drawers (
                id          TEXT PRIMARY KEY,
                content     TEXT NOT NULL,
                wing        TEXT NOT NULL,
                room        TEXT NOT NULL,
                hall        TEXT NOT NULL,
                source_file TEXT,
                date        TEXT,
                importance  REAL NOT NULL DEFAULT 1.0,
                embedding   vector(384),
                content_hash TEXT
            )
        ").execute(&self.pool).await?;
        sqlx::query("CREATE INDEX IF NOT EXISTS drawers_wing_idx ON drawers(wing)")
            .execute(&self.pool).await?;
        sqlx::query("CREATE INDEX IF NOT EXISTS drawers_room_idx ON drawers(room)")
            .execute(&self.pool).await?;
        Ok(())
    }

    /// Builds the vector similarity search SQL.
    /// Uses pgvector's `<=>` cosine distance operator.
    /// Public so unit tests can verify SQL construction without a live database.
    /// $1 is always the query embedding vector; wing/room/hall get sequential $N slots.
    pub fn build_search_sql(wing: Option<&str>, room: Option<&str>, hall: Option<&str>, n: usize) -> String {
        let mut conditions: Vec<String> = Vec::new();
        let mut param_idx = 2usize; // $1 is reserved for the query embedding vector
        if wing.is_some() {
            conditions.push(format!("wing = ${param_idx}"));
            param_idx += 1;
        }
        if room.is_some() {
            conditions.push(format!("room = ${param_idx}"));
            param_idx += 1;
        }
        if hall.is_some() {
            conditions.push(format!("hall = ${param_idx}"));
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", conditions.join(" AND "))
        };

        format!(
            "SELECT id, content, wing, room, hall, source_file, date, importance, \
             embedding::text, 1 - (embedding <=> $1) AS score \
             FROM drawers{where_clause} \
             ORDER BY score DESC \
             LIMIT {n}"
        )
    }
}

#[async_trait]
impl StorageBackend for PgBackend {
    async fn add_drawer(&self, drawer: Drawer) -> anyhow::Result<String> {
        let content_hash = hex::encode(Sha256::digest(drawer.content.as_bytes()));
        let embedding = drawer.embedding.as_deref().map(|e| Vector::from(e.to_vec()));
        sqlx::query(
            "INSERT INTO drawers (id, content, wing, room, hall, source_file, date, importance, embedding, content_hash)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
             ON CONFLICT (id) DO NOTHING"
        )
        .bind(&drawer.id)
        .bind(&drawer.content)
        .bind(&drawer.wing)
        .bind(&drawer.room)
        .bind(&drawer.hall)
        .bind(&drawer.source_file)
        .bind(&drawer.date)
        .bind(drawer.importance)
        .bind(embedding)
        .bind(&content_hash)
        .execute(&self.pool)
        .await
        .context("failed to insert drawer")?;
        Ok(drawer.id)
    }

    async fn delete_drawer(&self, id: &str) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM drawers WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .context("failed to delete drawer")?;
        Ok(())
    }

    async fn get_drawer(&self, id: &str) -> anyhow::Result<Option<Drawer>> {
        let row = sqlx::query_as::<_, DrawerRow>(
            "SELECT id, content, wing, room, hall, source_file, date, importance, embedding::text
             FROM drawers WHERE id = $1"
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .context("failed to get drawer")?;
        Ok(row.map(DrawerRow::into_drawer))
    }

    async fn list_drawers(&self, filter: DrawerFilter, limit: usize) -> anyhow::Result<Vec<Drawer>> {
        // Build query with optional filters
        let mut conditions: Vec<String> = Vec::new();
        let mut binds: Vec<String> = Vec::new();
        let mut param_idx = 1usize;

        if let Some(w) = &filter.wing {
            conditions.push(format!("wing = ${param_idx}"));
            binds.push(w.clone());
            param_idx += 1;
        }
        if let Some(r) = &filter.room {
            conditions.push(format!("room = ${param_idx}"));
            binds.push(r.clone());
            param_idx += 1;
        }
        if let Some(h) = &filter.hall {
            conditions.push(format!("hall = ${param_idx}"));
            binds.push(h.clone());
            param_idx += 1;
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", conditions.join(" AND "))
        };

        let sql = format!(
            "SELECT id, content, wing, room, hall, source_file, date, importance, embedding::text \
             FROM drawers{where_clause} \
             ORDER BY importance DESC \
             LIMIT ${param_idx}"
        );

        let mut query = sqlx::query_as::<_, DrawerRow>(&sql);
        for b in &binds {
            query = query.bind(b);
        }
        query = query.bind(limit as i64);

        let rows = query.fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(DrawerRow::into_drawer).collect())
    }

    async fn search_drawers(
        &self,
        query_embedding: &[f32],
        filter: DrawerFilter,
        n: usize,
    ) -> anyhow::Result<Vec<DrawerHit>> {
        let sql = Self::build_search_sql(
            filter.wing.as_deref(),
            filter.room.as_deref(),
            filter.hall.as_deref(),
            n,
        );
        let qvec = Vector::from(query_embedding.to_vec());

        let mut query = sqlx::query_as::<_, SearchRow>(&sql).bind(qvec);
        if let Some(w) = &filter.wing {
            query = query.bind(w);
        }
        if let Some(r) = &filter.room {
            query = query.bind(r);
        }
        if let Some(h) = &filter.hall {
            query = query.bind(h);
        }

        let rows = query.fetch_all(&self.pool).await?;
        Ok(rows.into_iter().map(|r| DrawerHit {
            similarity: r.score,
            drawer: Drawer {
                id: r.id,
                content: r.content,
                wing: r.wing,
                room: r.room,
                hall: r.hall,
                source_file: r.source_file,
                date: r.date,
                importance: r.importance,
                embedding: None, // omit embedding from search results
            },
        }).collect())
    }

    async fn check_duplicate(&self, content_hash: &str) -> anyhow::Result<bool> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM drawers WHERE content_hash = $1"
        )
        .bind(content_hash)
        .fetch_one(&self.pool)
        .await?;
        Ok(count > 0)
    }

    async fn list_wings(&self) -> anyhow::Result<Vec<WingStats>> {
        let rows = sqlx::query_as::<_, (String, i64)>(
            "SELECT wing, COUNT(*) AS count FROM drawers GROUP BY wing ORDER BY wing"
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(|(name, count)| WingStats { name, count: count as usize }).collect())
    }

    async fn list_rooms(&self, wing: Option<&str>) -> anyhow::Result<Vec<RoomStats>> {
        let rows: Vec<(String, String, i64)> = if let Some(w) = wing {
            sqlx::query_as(
                "SELECT room, wing, COUNT(*) AS count FROM drawers WHERE wing = $1 GROUP BY room, wing ORDER BY wing, room"
            )
            .bind(w)
            .fetch_all(&self.pool)
            .await?
        } else {
            sqlx::query_as(
                "SELECT room, wing, COUNT(*) AS count FROM drawers GROUP BY room, wing ORDER BY wing, room"
            )
            .fetch_all(&self.pool)
            .await?
        };
        Ok(rows.into_iter().map(|(name, wing, count)| RoomStats { name, wing, count: count as usize }).collect())
    }

    async fn drawer_count(&self) -> anyhow::Result<usize> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM drawers")
            .fetch_one(&self.pool)
            .await?;
        Ok(count as usize)
    }
}

// ── Row types for sqlx deserialization ─────────────────────────────────────────

#[derive(sqlx::FromRow)]
struct DrawerRow {
    id: String,
    content: String,
    wing: String,
    room: String,
    hall: String,
    source_file: Option<String>,
    date: Option<String>,
    importance: f32,
    embedding: Option<String>, // stored as text, parsed back to Vec<f32>
}

impl DrawerRow {
    fn into_drawer(self) -> Drawer {
        let embedding = self.embedding.and_then(|s| {
            // pgvector text format: "[0.1,0.2,...]"
            let trimmed = s.trim_matches(|c| c == '[' || c == ']');
            if trimmed.is_empty() {
                None
            } else {
                let v: Vec<f32> = trimmed.split(',')
                    .filter_map(|x| x.trim().parse().ok())
                    .collect();
                if v.is_empty() { None } else { Some(v) }
            }
        });
        Drawer {
            id: self.id,
            content: self.content,
            wing: self.wing,
            room: self.room,
            hall: self.hall,
            source_file: self.source_file,
            date: self.date,
            importance: self.importance,
            embedding,
        }
    }
}

#[derive(sqlx::FromRow)]
struct SearchRow {
    id: String,
    content: String,
    wing: String,
    room: String,
    hall: String,
    source_file: Option<String>,
    date: Option<String>,
    importance: f32,
    #[sqlx(rename = "embedding")]
    _embedding: Option<String>,
    score: f32,
}
