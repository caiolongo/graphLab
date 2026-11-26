use std::time::Instant;

use async_trait::async_trait;
use futures_util::TryStreamExt;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::{Column as _, Executor, Row, TypeInfo};

use super::decode::{bind_params, sqlite_value};
use super::{
    pool_idle_timeout, require, schema_from_rows, with_timeout, DataSource, Params, QuerySpec,
    RowCollector,
};
use crate::error::Result;
use crate::models::{Column, DataSource as Config, DataSourceOptions, ResultSet, Schema};

pub struct Sqlite {
    pool: SqlitePool,
    limits: DataSourceOptions,
}

impl Sqlite {
    pub fn new(config: &Config) -> Result<Self> {
        // Camada 3: arquivo aberto em `mode=ro` e `query_only`, então nem a conexão nem
        // a sessão conseguem escrever.
        let opts = SqliteConnectOptions::new()
            .filename(require(&config.database, "database")?)
            .read_only(true)
            .create_if_missing(false)
            .pragma("query_only", "ON");
        let pool = SqlitePoolOptions::new()
            .max_connections(2)
            .min_connections(0)
            .idle_timeout(pool_idle_timeout())
            .connect_lazy_with(opts);
        Ok(Self {
            pool,
            limits: config.options.clone(),
        })
    }

    async fn run(&self, sql: &str, params: &Params, limits: &DataSourceOptions) -> Result<ResultSet> {
        with_timeout(limits.timeout_ms, async {
            let started = Instant::now();
            let mut tx = self.pool.begin().await?;
            let mut collector = RowCollector::new(limits);
            let mut columns: Option<Vec<Column>> = None;
            {
                let mut stream = bind_params!(sqlx::query(sql), params).fetch(&mut *tx);
                while let Some(row) = stream.try_next().await? {
                    if columns.is_none() {
                        columns = Some(
                            row.columns()
                                .iter()
                                .map(|c| Column {
                                    name: c.name().to_string(),
                                    type_name: c.type_info().name().to_lowercase(),
                                })
                                .collect(),
                        );
                    }
                    let values = (0..row.len()).map(|i| sqlite_value(&row, i)).collect();
                    if !collector.push(values) {
                        break;
                    }
                }
            }
            let columns = match columns {
                Some(c) => c,
                None => (&mut *tx)
                    .describe(sql)
                    .await?
                    .columns()
                    .iter()
                    .map(|c| Column {
                        name: c.name().to_string(),
                        type_name: c.type_info().name().to_lowercase(),
                    })
                    .collect(),
            };
            tx.rollback().await?;
            Ok(ResultSet {
                columns,
                rows: collector.rows,
                truncated: collector.truncated,
                elapsed_ms: started.elapsed().as_millis() as u64,
            })
        })
        .await
    }
}

const SCHEMA_SQL: &str = "
SELECT NULL, m.name, p.name, p.type
FROM sqlite_master m
JOIN pragma_table_info(m.name) p
WHERE m.type IN ('table', 'view') AND m.name NOT LIKE 'sqlite_%'
ORDER BY m.name, p.cid";

#[async_trait]
impl DataSource for Sqlite {
    async fn test(&self) -> Result<()> {
        self.run("SELECT 1", &vec![], &self.limits).await.map(|_| ())
    }

    async fn schema(&self) -> Result<Schema> {
        let mut limits = self.limits.clone();
        limits.max_rows = 50_000;
        let rs = self.run(SCHEMA_SQL, &vec![], &limits).await?;
        Ok(schema_from_rows(rs.rows))
    }

    /// O arquivo é sempre aberto em modo somente leitura.
    async fn check_write_permission(&self) -> Result<bool> {
        Ok(false)
    }

    async fn query(&self, q: &QuerySpec, params: &Params) -> Result<ResultSet> {
        self.run(&q.sql, params, &q.limits).await
    }

    async fn close(&self) {
        self.pool.close().await;
    }
}
