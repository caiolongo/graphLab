//! Conversão de linhas dos drivers `sqlx` para `serde_json::Value` e bind de parâmetros.
//!
//! Cada banco tem sua lista de tipos tentados em ordem. O `try_get` do `sqlx` checa a
//! compatibilidade do tipo antes de decodificar, então a primeira entrada compatível vence.

use base64::Engine;
use serde_json::{Number, Value};

pub(crate) fn num_f64(v: f64) -> Value {
    Number::from_f64(v).map(Value::Number).unwrap_or(Value::Null)
}

pub(crate) fn decimal(v: rust_decimal::Decimal) -> Value {
    use rust_decimal::prelude::ToPrimitive;
    match v.to_f64() {
        Some(f) => num_f64(f),
        None => Value::String(v.to_string()),
    }
}

pub(crate) fn bytes(v: Vec<u8>) -> Value {
    match String::from_utf8(v) {
        Ok(s) => Value::String(s),
        Err(e) => Value::String(format!(
            "base64:{}",
            base64::engine::general_purpose::STANDARD.encode(e.into_bytes())
        )),
    }
}

/// Gera `fn $name(row, i) -> Value` para um tipo de linha do `sqlx`.
macro_rules! row_decoder {
    ($name:ident, $row:ty, [$($t:ty => $conv:expr),* $(,)?]) => {
        pub(crate) fn $name(row: &$row, i: usize) -> serde_json::Value {
            use sqlx::{Column, Row, TypeInfo, ValueRef};
            match row.try_get_raw(i) {
                Ok(raw) if !raw.is_null() => {}
                _ => return serde_json::Value::Null,
            }
            let type_name = row.columns()[i].type_info().name().to_ascii_uppercase();
            if matches!(type_name.as_str(), "BOOL" | "BOOLEAN") {
                if let Ok(Some(b)) = row.try_get::<Option<bool>, _>(i) {
                    return serde_json::Value::Bool(b);
                }
            }
            $(
                if let Ok(Some(v)) = row.try_get::<Option<$t>, _>(i) {
                    let convert: fn($t) -> serde_json::Value = $conv;
                    return convert(v);
                }
            )*
            serde_json::Value::String(format!("<{}>", type_name.to_lowercase()))
        }
    };
}

/// Faz bind de parâmetros JSON numa `sqlx::query`.
macro_rules! bind_params {
    ($query:expr, $params:expr) => {{
        let mut q = $query;
        for p in $params.iter() {
            q = match p {
                serde_json::Value::Null => q.bind(None::<String>),
                serde_json::Value::Bool(b) => q.bind(*b),
                serde_json::Value::Number(n) => match n.as_i64() {
                    Some(i) => q.bind(i),
                    None => q.bind(n.as_f64()),
                },
                serde_json::Value::String(s) => q.bind(s.clone()),
                other => q.bind(other.to_string()),
            };
        }
        q
    }};
}

pub(crate) use bind_params;

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};

fn s<T: ToString>(v: T) -> Value {
    Value::String(v.to_string())
}

row_decoder!(pg_value, sqlx::postgres::PgRow, [
    i16 => |v| Value::from(v),
    i32 => |v| Value::from(v),
    i64 => |v| Value::from(v),
    f32 => |v| num_f64(v as f64),
    f64 => num_f64,
    rust_decimal::Decimal => decimal,
    String => Value::String,
    Value => |v| v,
    uuid::Uuid => s,
    DateTime<Utc> => |v| Value::String(v.to_rfc3339()),
    NaiveDateTime => |v| Value::String(v.format("%Y-%m-%dT%H:%M:%S%.f").to_string()),
    NaiveDate => s,
    NaiveTime => s,
    Vec<u8> => bytes,
]);

row_decoder!(mysql_value, sqlx::mysql::MySqlRow, [
    i64 => |v| Value::from(v),
    u64 => |v| Value::from(v),
    f32 => |v| num_f64(v as f64),
    f64 => num_f64,
    rust_decimal::Decimal => decimal,
    String => Value::String,
    Value => |v| v,
    DateTime<Utc> => |v| Value::String(v.to_rfc3339()),
    NaiveDateTime => |v| Value::String(v.format("%Y-%m-%dT%H:%M:%S%.f").to_string()),
    NaiveDate => s,
    NaiveTime => s,
    Vec<u8> => bytes,
]);

row_decoder!(sqlite_value, sqlx::sqlite::SqliteRow, [
    i64 => |v| Value::from(v),
    f64 => num_f64,
    String => Value::String,
    Vec<u8> => bytes,
]);
