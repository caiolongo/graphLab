use std::time::Instant;

use async_trait::async_trait;
use futures_util::TryStreamExt;
use serde_json::Value;
use sqlx::mysql::{MySqlConnectOptions, MySqlPool, MySqlPoolOptions, MySqlSslMode};
use sqlx::{Column as _, Executor, Row, TypeInfo};

use super::decode::{bind_params, mysql_value};
use super::{
    pool_idle_timeout, require, schema_from_rows, with_timeout, DataSource, Params, QuerySpec,
    RowCollector,
};
use crate::error::Result;
use crate::models::{Column, DataSource as Config, DataSourceOptions, ResultSet, Schema};

pub struct MySql {
    pool: MySqlPool,
    limits: DataSourceOptions,
}

impl MySql {
    pub fn new(config: &Config, password: Option<String>) -> Result<Self> {
        let mut opts = MySqlConnectOptions::new()
            .host(require(&config.host, "host")?)
            .port(config.port.unwrap_or(3306))
            .database(require(&config.database, "database")?)
            .username(require(&config.username, "username")?)
            .ssl_mode(if config.options.ssl {
                MySqlSslMode::Required
            } else {
                MySqlSslMode::Preferred
            });
        if let Some(p) = password {
            opts = opts.password(&p);
        }
        let timeout_ms = config.options.timeout_ms;
        let pool = MySqlPoolOptions::new()
            .max_connections(4)
            .min_connections(0)
            .idle_timeout(pool_idle_timeout())
            .acquire_timeout(std::time::Duration::from_millis(timeout_ms))
            .after_connect(move |conn, _meta| {
                Box::pin(async move {
                    // Camada 3: toda transação desta sessão é read-only. Como o guard
                    // rejeita `SET`, a query do usuário não consegue desfazer isso.
                    conn.execute("SET SESSION TRANSACTION READ ONLY").await?;
                    // Camada 4: MySQL usa MAX_EXECUTION_TIME; MariaDB não tem a variável,
                    // e lá vale o timeout do app.
                    let max_time = format!("SET SESSION MAX_EXECUTION_TIME = {timeout_ms}");
                    let _ = conn.execute(max_time.as_str()).await;
                    Ok(())
                })
            })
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
                    let values = (0..row.len()).map(|i| mysql_value(&row, i)).collect();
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
SELECT CAST(TABLE_SCHEMA AS CHAR), CAST(TABLE_NAME AS CHAR),
       CAST(COLUMN_NAME AS CHAR), CAST(DATA_TYPE AS CHAR)
FROM information_schema.COLUMNS
WHERE TABLE_SCHEMA = DATABASE()
ORDER BY TABLE_NAME, ORDINAL_POSITION";

/// Procura privilégios de escrita do usuário atual em qualquer nível (global, banco, tabela).
const CAN_WRITE_SQL: &str = "
SELECT COUNT(*) FROM (
  SELECT PRIVILEGE_TYPE, GRANTEE FROM information_schema.USER_PRIVILEGES
  UNION ALL SELECT PRIVILEGE_TYPE, GRANTEE FROM information_schema.SCHEMA_PRIVILEGES
  UNION ALL SELECT PRIVILEGE_TYPE, GRANTEE FROM information_schema.TABLE_PRIVILEGES
) p
WHERE p.GRANTEE = CONCAT('''', SUBSTRING_INDEX(CURRENT_USER(), '@', 1), '''@''',
                         SUBSTRING_INDEX(CURRENT_USER(), '@', -1), '''')
  AND p.PRIVILEGE_TYPE IN ('INSERT', 'UPDATE', 'DELETE', 'DROP', 'ALTER', 'CREATE',
                           'INDEX', 'CREATE VIEW', 'TRIGGER', 'SUPER')";

#[async_trait]
impl DataSource for MySql {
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
        let count = rs
            .rows
            .first()
            .and_then(|r| r.first())
            .and_then(Value::as_i64)
            .unwrap_or(0);
        Ok(count > 0)
    }

    async fn query(&self, q: &QuerySpec, params: &Params) -> Result<ResultSet> {
        self.run(&q.sql, params, &q.limits).await
    }

    async fn close(&self) {
        self.pool.close().await;
    }
}
