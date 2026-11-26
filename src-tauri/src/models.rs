//! Tipos compartilhados entre store, drivers e comandos IPC. Os nomes dos campos
//! (camelCase no JSON) são espelhados em `src/ipc/types.ts`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DataSourceKind {
    Postgres,
    Mysql,
    Sqlite,
}

impl DataSourceKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            DataSourceKind::Postgres => "postgres",
            DataSourceKind::Mysql => "mysql",
            DataSourceKind::Sqlite => "sqlite",
        }
    }

    pub fn parse(s: &str) -> crate::error::Result<Self> {
        match s {
            "postgres" => Ok(DataSourceKind::Postgres),
            "mysql" => Ok(DataSourceKind::Mysql),
            "sqlite" => Ok(DataSourceKind::Sqlite),
            other => Err(crate::error::AppError::Invalid(format!(
                "tipo de banco desconhecido: {other}"
            ))),
        }
    }
}

/// Limites da camada 4. Ficam em `datasource.options_json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DataSourceOptions {
    pub timeout_ms: u64,
    pub max_rows: usize,
    pub max_bytes: usize,
    pub ssl: bool,
}

impl Default for DataSourceOptions {
    fn default() -> Self {
        Self {
            timeout_ms: 15_000,
            max_rows: 5_000,
            max_bytes: 10 * 1024 * 1024,
            ssl: false,
        }
    }
}

/// Conexão como o frontend enxerga: nunca leva senha.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataSource {
    pub id: String,
    pub name: String,
    pub kind: DataSourceKind,
    pub host: Option<String>,
    pub port: Option<u16>,
    /// Nome do banco; no SQLite, o caminho do arquivo.
    pub database: Option<String>,
    pub username: Option<String>,
    #[serde(skip_serializing)]
    pub credential_id: Option<String>,
    pub has_password: bool,
    pub options: DataSourceOptions,
    pub cache_to_disk: bool,
}

/// Entrada de `datasource_save`. `password`:
/// `None` mantém a senha atual, `Some("")` remove, `Some(x)` substitui.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataSourceInput {
    pub id: Option<String>,
    pub name: String,
    pub kind: DataSourceKind,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub database: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    #[serde(default)]
    pub options: DataSourceOptions,
    #[serde(default)]
    pub cache_to_disk: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryParam {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub default: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedQuery {
    pub id: String,
    pub datasource_id: String,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub params: Vec<QueryParam>,
    pub ttl_seconds: u64,
    pub auto_refresh_seconds: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryInput {
    pub id: Option<String>,
    pub datasource_id: String,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub params: Vec<QueryParam>,
    pub ttl_seconds: Option<u64>,
    pub auto_refresh_seconds: Option<u64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct Layout {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub query_id: Option<String>,
    pub title: Option<String>,
    pub html: String,
    pub css: String,
    pub js: String,
    pub layout: Layout,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub filters: serde_json::Value,
    #[serde(default)]
    pub cards: Vec<Card>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    pub id: String,
    pub name: String,
    pub card_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Column {
    pub name: String,
    #[serde(rename = "type")]
    pub type_name: String,
}

/// Resultado normalizado: todo driver devolve isto.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultSet {
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<serde_json::Value>>,
    pub truncated: bool,
    pub elapsed_ms: u64,
}

impl ResultSet {
    /// Tamanho aproximado em bytes, usado pelo limite de memória do cache.
    pub fn approx_bytes(&self) -> usize {
        self.rows
            .iter()
            .flatten()
            .map(crate::datasource::value_size)
            .sum::<usize>()
            + self.columns.len() * 32
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryResult {
    #[serde(flatten)]
    pub result: ResultSet,
    /// Unix epoch em ms de quando o banco respondeu.
    pub updated_at: i64,
    pub from_cache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaColumn {
    pub name: String,
    #[serde(rename = "type")]
    pub type_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaTable {
    pub schema: Option<String>,
    pub name: String,
    pub columns: Vec<SchemaColumn>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Schema {
    pub tables: Vec<SchemaTable>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestReport {
    pub ok: bool,
    pub can_write: bool,
    pub table_count: usize,
    pub elapsed_ms: u64,
}
