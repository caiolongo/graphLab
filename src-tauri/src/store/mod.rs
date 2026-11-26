//! SQLite local de metadados (pasta de dados do app). Migrations em `src-tauri/migrations`.

use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};
use sqlx::Row;

use crate::error::{AppError, Result};
use crate::models::{
    Card, Dashboard, DashboardSummary, DataSource, DataSourceKind, DataSourceOptions, Layout,
    QueryParam, SavedQuery,
};

pub struct Store {
    pool: SqlitePool,
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

impl Store {
    pub async fn open(path: &Path) -> Result<Self> {
        let opts = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .foreign_keys(true);
        Self::connect(opts).await
    }

    /// Banco em memória, para testes.
    #[cfg(test)]
    pub async fn open_in_memory() -> Result<Self> {
        use std::str::FromStr;
        let opts = SqliteConnectOptions::from_str("sqlite::memory:")?.foreign_keys(true);
        Self::connect(opts).await
    }

    async fn connect(opts: SqliteConnectOptions) -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        Ok(Self { pool })
    }

    // ───────────────────────── datasources ─────────────────────────

    fn row_to_datasource(row: &sqlx::sqlite::SqliteRow) -> Result<DataSource> {
        let options: DataSourceOptions = row
            .get::<Option<String>, _>("options_json")
            .map(|s| serde_json::from_str(&s))
            .transpose()?
            .unwrap_or_default();
        let credential_id: Option<String> = row.get("credential_id");
        Ok(DataSource {
            id: row.get("id"),
            name: row.get("name"),
            kind: DataSourceKind::parse(row.get::<&str, _>("kind"))?,
            host: row.get("host"),
            port: row.get::<Option<i64>, _>("port").map(|p| p as u16),
            database: row.get("database"),
            username: row.get("username"),
            has_password: credential_id.is_some(),
            credential_id,
            options,
            cache_to_disk: row.get::<i64, _>("cache_to_disk") != 0,
        })
    }

    pub async fn datasource_list(&self) -> Result<Vec<DataSource>> {
        sqlx::query("SELECT * FROM datasource ORDER BY name")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(Self::row_to_datasource)
            .collect()
    }

    pub async fn datasource_get(&self, id: &str) -> Result<DataSource> {
        let row = sqlx::query("SELECT * FROM datasource WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("conexão {id}")))?;
        Self::row_to_datasource(&row)
    }

    pub async fn datasource_upsert(&self, ds: &DataSource) -> Result<()> {
        sqlx::query(
            "INSERT INTO datasource
               (id, name, kind, host, port, database, username, credential_id, options_json, cache_to_disk)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name, kind = excluded.kind, host = excluded.host,
               port = excluded.port, database = excluded.database, username = excluded.username,
               credential_id = excluded.credential_id, options_json = excluded.options_json,
               cache_to_disk = excluded.cache_to_disk",
        )
        .bind(&ds.id)
        .bind(&ds.name)
        .bind(ds.kind.as_str())
        .bind(&ds.host)
        .bind(ds.port.map(i64::from))
        .bind(&ds.database)
        .bind(&ds.username)
        .bind(&ds.credential_id)
        .bind(serde_json::to_string(&ds.options)?)
        .bind(ds.cache_to_disk as i64)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn datasource_delete(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM datasource WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ───────────────────────── queries ─────────────────────────

    fn row_to_query(row: &sqlx::sqlite::SqliteRow) -> Result<SavedQuery> {
        let params: Vec<QueryParam> = row
            .get::<Option<String>, _>("params_json")
            .map(|s| serde_json::from_str(&s))
            .transpose()?
            .unwrap_or_default();
        Ok(SavedQuery {
            id: row.get("id"),
            datasource_id: row.get("datasource_id"),
            name: row.get("name"),
            text: row.get("text"),
            params,
            ttl_seconds: row.get::<i64, _>("ttl_seconds").max(0) as u64,
            auto_refresh_seconds: row
                .get::<Option<i64>, _>("auto_refresh_seconds")
                .map(|v| v.max(0) as u64),
        })
    }

    pub async fn query_list(&self) -> Result<Vec<SavedQuery>> {
        sqlx::query("SELECT * FROM query ORDER BY name")
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(Self::row_to_query)
            .collect()
    }

    pub async fn query_get(&self, id: &str) -> Result<SavedQuery> {
        let row = sqlx::query("SELECT * FROM query WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("query {id}")))?;
        Self::row_to_query(&row)
    }

    pub async fn query_upsert(&self, q: &SavedQuery) -> Result<()> {
        sqlx::query(
            "INSERT INTO query (id, datasource_id, name, text, params_json, ttl_seconds, auto_refresh_seconds)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               datasource_id = excluded.datasource_id, name = excluded.name, text = excluded.text,
               params_json = excluded.params_json, ttl_seconds = excluded.ttl_seconds,
               auto_refresh_seconds = excluded.auto_refresh_seconds",
        )
        .bind(&q.id)
        .bind(&q.datasource_id)
        .bind(&q.name)
        .bind(&q.text)
        .bind(serde_json::to_string(&q.params)?)
        .bind(q.ttl_seconds as i64)
        .bind(q.auto_refresh_seconds.map(|v| v as i64))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn query_delete(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM query WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ───────────────────────── dashboards ─────────────────────────

    pub async fn dashboard_list(&self) -> Result<Vec<DashboardSummary>> {
        let rows = sqlx::query(
            "SELECT d.id, d.name, (SELECT count(*) FROM card c WHERE c.dashboard_id = d.id) AS n
             FROM dashboard d ORDER BY d.name",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .iter()
            .map(|r| DashboardSummary {
                id: r.get("id"),
                name: r.get("name"),
                card_count: r.get("n"),
            })
            .collect())
    }

    pub async fn dashboard_get(&self, id: &str) -> Result<Dashboard> {
        let row = sqlx::query("SELECT * FROM dashboard WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("dashboard {id}")))?;
        let cards = sqlx::query("SELECT * FROM card WHERE dashboard_id = ? ORDER BY rowid")
            .bind(id)
            .fetch_all(&self.pool)
            .await?
            .iter()
            .map(|r| {
                let layout: Layout = serde_json::from_str(r.get::<&str, _>("layout_json"))?;
                Ok(Card {
                    id: r.get("id"),
                    query_id: r.get("query_id"),
                    title: r.get("title"),
                    html: r.get("html"),
                    css: r.get("css"),
                    js: r.get("js"),
                    layout,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Dashboard {
            id: row.get("id"),
            name: row.get("name"),
            filters: row
                .get::<Option<String>, _>("filters_json")
                .map(|s| serde_json::from_str(&s))
                .transpose()?
                .unwrap_or(serde_json::Value::Null),
            cards,
        })
    }

    /// Grava o dashboard inteiro (cards e layout) numa transação: cards que não vierem na
    /// lista são removidos.
    pub async fn dashboard_save(&self, mut d: Dashboard) -> Result<Dashboard> {
        if d.id.is_empty() {
            d.id = new_id();
        }
        let mut tx = self.pool.begin().await?;
        sqlx::query(
            "INSERT INTO dashboard (id, name, filters_json) VALUES (?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, filters_json = excluded.filters_json",
        )
        .bind(&d.id)
        .bind(&d.name)
        .bind(serde_json::to_string(&d.filters)?)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM card WHERE dashboard_id = ?")
            .bind(&d.id)
            .execute(&mut *tx)
            .await?;
        for card in d.cards.iter_mut() {
            if card.id.is_empty() {
                card.id = new_id();
            }
            sqlx::query(
                "INSERT INTO card (id, dashboard_id, query_id, title, html, css, js, layout_json)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&card.id)
            .bind(&d.id)
            .bind(&card.query_id)
            .bind(&card.title)
            .bind(&card.html)
            .bind(&card.css)
            .bind(&card.js)
            .bind(serde_json::to_string(&card.layout)?)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(d)
    }

    pub async fn dashboard_delete(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM dashboard WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

pub fn generate_id() -> String {
    new_id()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ds() -> DataSource {
        DataSource {
            id: "ds1".into(),
            name: "Local".into(),
            kind: DataSourceKind::Sqlite,
            host: None,
            port: None,
            database: Some("/tmp/x.db".into()),
            username: None,
            credential_id: None,
            has_password: false,
            options: DataSourceOptions::default(),
            cache_to_disk: false,
        }
    }

    #[tokio::test]
    async fn roundtrip_and_cascade() {
        let store = Store::open_in_memory().await.unwrap();
        store.datasource_upsert(&ds()).await.unwrap();
        assert_eq!(store.datasource_list().await.unwrap().len(), 1);

        let q = SavedQuery {
            id: "q1".into(),
            datasource_id: "ds1".into(),
            name: "Vendas".into(),
            text: "SELECT 1".into(),
            params: vec![],
            ttl_seconds: 300,
            auto_refresh_seconds: None,
        };
        store.query_upsert(&q).await.unwrap();

        let saved = store
            .dashboard_save(Dashboard {
                id: String::new(),
                name: "Geral".into(),
                filters: serde_json::Value::Null,
                cards: vec![Card {
                    id: String::new(),
                    query_id: Some("q1".into()),
                    title: Some("Total".into()),
                    html: "<b>{{rows.0.[0]}}</b>".into(),
                    css: String::new(),
                    js: String::new(),
                    layout: Layout { x: 0, y: 0, w: 4, h: 3 },
                }],
            })
            .await
            .unwrap();
        let loaded = store.dashboard_get(&saved.id).await.unwrap();
        assert_eq!(loaded.cards.len(), 1);
        assert_eq!(loaded.cards[0].layout.w, 4);

        // apagar a conexão apaga as queries e solta os cards
        store.datasource_delete("ds1").await.unwrap();
        assert!(store.query_list().await.unwrap().is_empty());
        let loaded = store.dashboard_get(&saved.id).await.unwrap();
        assert_eq!(loaded.cards[0].query_id, None);
    }
}
