use std::time::Instant;

use async_trait::async_trait;
use futures_util::TryStreamExt;
use serde_json::Value;
use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions, PgSslMode};
use sqlx::{Column as _, Executor, Row, TypeInfo};

use super::decode::{bind_params, pg_value};
use super::{
    pool_idle_timeout, require, schema_from_rows, with_timeout, DataSource, Params, QuerySpec,
    RowCollector,
};
use crate::error::Result;
use crate::models::{Column, DataSource as Config, DataSourceOptions, ResultSet, Schema};

pub struct Postgres {
    pool: PgPool,
    limits: DataSourceOptions,
}

impl Postgres {
    pub fn new(config: &Config, password: Option<String>) -> Result<Self> {
        let mut opts = PgConnectOptions::new()
            .host(require(&config.host, "host")?)
            .port(config.port.unwrap_or(5432))
            .database(require(&config.database, "database")?)
            .username(require(&config.username, "username")?)
            .application_name("graphlab")
            .ssl_mode(if config.options.ssl {
                PgSslMode::Require
            } else {
                PgSslMode::Prefer
            })
            // Camada 3, reforço: toda transação da sessão já nasce read-only.
            .options([("default_transaction_read_only", "on")]);
        if let Some(p) = password {
            opts = opts.password(&p);
        }
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .min_connections(0)
            .idle_timeout(pool_idle_timeout())
            .acquire_timeout(std::time::Duration::from_millis(config.options.timeout_ms))
            .connect_lazy_with(opts);
        Ok(Self {
            pool,
            limits: config.options.clone(),
        })
    }

    /// Camada 3: `BEGIN` + `SET TRANSACTION READ ONLY` + `statement_timeout`, sempre com
    /// `ROLLBACK` no fim (ou no drop da transação, se algo falhar no meio).
    async fn run(&self, sql: &str, params: &Params, limits: &DataSourceOptions) -> Result<ResultSet> {
        with_timeout(limits.timeout_ms, async {
            let started = Instant::now();
            let mut tx = self.pool.begin().await?;
            let setup = format!(
                "SET TRANSACTION READ ONLY; SET LOCAL statement_timeout = {}",
                limits.timeout_ms
            );
            (&mut *tx).execute(setup.as_str()).await?;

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
                    let values = (0..row.len()).map(|i| pg_value(&row, i)).collect();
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
SELECT table_schema::text, table_name::text, column_name::text, data_type::text
FROM information_schema.columns
WHERE table_schema NOT IN ('pg_catalog', 'information_schema')
  AND table_schema NOT LIKE 'pg_toast%'
ORDER BY table_schema, table_name, ordinal_position";

const CAN_WRITE_SQL: &str = "
SELECT
  coalesce((SELECT rolsuper FROM pg_roles WHERE rolname = current_user), false)
  OR EXISTS (
    SELECT 1 FROM information_schema.table_privileges
    WHERE grantee = current_user
      AND privilege_type IN ('INSERT', 'UPDATE', 'DELETE', 'TRUNCATE')
      AND table_schema NOT IN ('pg_catalog', 'information_schema'))
  OR has_database_privilege(current_database(), 'CREATE')
  OR EXISTS (
    SELECT 1 FROM pg_namespace
    WHERE nspname NOT LIKE 'pg\\_%' AND nspname <> 'information_schema'
      AND has_schema_privilege(oid, 'CREATE'))";

#[async_trait]
impl DataSource for Postgres {
    async fn test(&self) -> Result<()> {
        self.run("SELECT 1", &vec![], &self.limits).await.map(|_| ())
    }

    async fn schema(&self) -> Result<Schema> {
        let mut limits = self.limits.clone();
        limits.max_rows = 50_000;
        let rs = self.run(SCHEMA_SQL, &vec![], &limits).await?;
        Ok(schema_from_rows(rs.rows))
    }

    async fn check_write_permission(&self) -> Result<bool> {
        let rs = self.run(CAN_WRITE_SQL, &vec![], &self.limits).await?;
        Ok(matches!(rs.rows.first().and_then(|r| r.first()), Some(Value::Bool(true))))
    }

    async fn query(&self, q: &QuerySpec, params: &Params) -> Result<ResultSet> {
        self.run(&q.sql, params, &q.limits).await
    }

    async fn close(&self) {
        self.pool.close().await;
    }
}
