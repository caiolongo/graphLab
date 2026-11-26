use serde::{Serialize, Serializer};

/// Erro único do backend. Atravessa o IPC como `{ kind, message }`.
#[derive(Debug, Clone, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Guard(String),
    #[error("não encontrado: {0}")]
    NotFound(String),
    #[error("entrada inválida: {0}")]
    Invalid(String),
    #[error("tempo limite excedido ({0} ms)")]
    Timeout(u64),
    #[error("erro no banco: {0}")]
    Database(String),
    #[error("erro no keychain: {0}")]
    Secret(String),
    #[error("{0}")]
    Internal(String),
}

impl AppError {
    fn kind(&self) -> &'static str {
        match self {
            AppError::Guard(_) => "guard",
            AppError::NotFound(_) => "not_found",
            AppError::Invalid(_) => "invalid",
            AppError::Timeout(_) => "timeout",
            AppError::Database(_) => "database",
            AppError::Secret(_) => "secret",
            AppError::Internal(_) => "internal",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("AppError", 2)?;
        s.serialize_field("kind", self.kind())?;
        s.serialize_field("message", &self.to_string())?;
        s.end()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        AppError::Database(e.to_string())
    }
}

impl From<sqlx::migrate::MigrateError> for AppError {
    fn from(e: sqlx::migrate::MigrateError) -> Self {
        AppError::Internal(format!("migração falhou: {e}"))
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Invalid(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
