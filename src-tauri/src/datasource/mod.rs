//! Interface comum dos bancos. O resto do app só conhece `DataSource` e `ResultSet`.

mod decode;
mod mysql;
mod postgres;
mod sqlite;

#[cfg(test)]
mod tests;

use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;

use crate::error::{AppError, Result};
use crate::guard::ValidatedQuery;
use crate::models::{
    DataSource as DataSourceConfig, DataSourceKind, DataSourceOptions, ResultSet, Schema,
    SchemaColumn, SchemaTable,
};

/// Query já aprovada pelo guard, com os limites da camada 4.
pub struct QuerySpec {
    pub sql: String,
    pub limits: DataSourceOptions,
}

impl QuerySpec {
    /// Só aceita `ValidatedQuery`: não há como montar um `QuerySpec` para o usuário sem
    /// passar pelo guard.
    pub fn new(validated: &ValidatedQuery, limits: DataSourceOptions) -> Self {
        Self {
            sql: validated.normalized.clone(),
            limits,
        }
    }
}

/// Parâmetros posicionais (`$1`, `?`), sempre enviados por bind.
pub type Params = Vec<Value>;

#[async_trait]
pub trait DataSource: Send + Sync {
    async fn test(&self) -> Result<()>;
    /// Tabelas e colunas para o autocomplete.
    async fn schema(&self) -> Result<Schema>;
    /// `true` se o usuário da conexão consegue escrever em algo.
    async fn check_write_permission(&self) -> Result<bool>;
    async fn query(&self, q: &QuerySpec, params: &Params) -> Result<ResultSet>;
    async fn close(&self);
}

/// Cria o driver certo para a conexão. Não abre conexão: os pools são preguiçosos.
pub fn build(config: &DataSourceConfig, password: Option<String>) -> Result<Box<dyn DataSource>> {
    match config.kind {
        DataSourceKind::Postgres => Ok(Box::new(postgres::Postgres::new(config, password)?)),
        DataSourceKind::Mysql => Ok(Box::new(mysql::MySql::new(config, password)?)),
        DataSourceKind::Sqlite => Ok(Box::new(sqlite::Sqlite::new(config)?)),
    }
}

pub(crate) fn pool_idle_timeout() -> Duration {
    Duration::from_secs(300)
}

/// Camada 4: envolve a execução inteira num timeout do lado do app, além do timeout que
/// cada driver configura no próprio banco.
pub(crate) async fn with_timeout<T>(
    timeout_ms: u64,
    fut: impl std::future::Future<Output = Result<T>>,
) -> Result<T> {
    // Folga para o banco abortar primeiro e devolver o erro dele.
    let budget = Duration::from_millis(timeout_ms.saturating_add(2_000));
    match tokio::time::timeout(budget, fut).await {
        Ok(r) => r,
        Err(_) => Err(AppError::Timeout(timeout_ms)),
    }
}

/// Acumula linhas respeitando `max_rows` e `max_bytes`.
pub(crate) struct RowCollector {
    max_rows: usize,
    max_bytes: usize,
    bytes: usize,
    pub rows: Vec<Vec<Value>>,
    pub truncated: bool,
}

impl RowCollector {
    pub fn new(limits: &DataSourceOptions) -> Self {
        Self {
            max_rows: limits.max_rows.max(1),
            max_bytes: limits.max_bytes.max(1024),
            bytes: 0,
            rows: Vec::new(),
            truncated: false,
        }
    }

    /// Devolve `false` quando o limite foi atingido e a leitura deve parar.
    pub fn push(&mut self, row: Vec<Value>) -> bool {
        if self.rows.len() >= self.max_rows {
            self.truncated = true;
            return false;
        }
        self.bytes += row.iter().map(value_size).sum::<usize>();
        if self.bytes > self.max_bytes {
            self.truncated = true;
            return false;
        }
        self.rows.push(row);
        true
    }
}

pub fn value_size(v: &Value) -> usize {
    match v {
        Value::Null | Value::Bool(_) => 1,
        Value::Number(_) => 8,
        Value::String(s) => s.len(),
        Value::Array(a) => a.iter().map(value_size).sum::<usize>() + 2,
        Value::Object(o) => o.iter().map(|(k, v)| k.len() + value_size(v)).sum::<usize>() + 2,
    }
}

/// Agrupa linhas `[schema, tabela, coluna, tipo]` em `Schema`.
pub(crate) fn schema_from_rows(rows: Vec<Vec<Value>>) -> Schema {
    let text = |v: &Value| match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    let mut tables: Vec<SchemaTable> = Vec::new();
    for row in rows {
        let [schema, table, column, type_name] = match row.as_slice() {
            [a, b, c, d] => [text(a), text(b), text(c), text(d)],
            _ => continue,
        };
        let schema = (!schema.is_empty()).then_some(schema);
        let column = SchemaColumn { name: column, type_name };
        match tables.last_mut() {
            Some(t) if t.name == table && t.schema == schema => t.columns.push(column),
            _ => tables.push(SchemaTable {
                schema,
                name: table,
                columns: vec![column],
            }),
        }
    }
    Schema { tables }
}

pub(crate) fn require<'a>(value: &'a Option<String>, field: &str) -> Result<&'a str> {
    value
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AppError::Invalid(format!("o campo `{field}` é obrigatório")))
}
