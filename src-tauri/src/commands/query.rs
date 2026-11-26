use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::cache::cache_key;
use crate::datasource::QuerySpec;
use crate::error::{AppError, Result};
use crate::guard::validate_sql;
use crate::models::{QueryInput, QueryResult, SavedQuery};
use crate::state::AppState;
use crate::store::generate_id;

/// Linhas máximas no preview do editor.
const PREVIEW_MAX_ROWS: usize = 500;

#[derive(Serialize)]
pub struct Validation {
    normalized: String,
}

#[tauri::command]
pub async fn query_list(state: State<'_, AppState>) -> Result<Vec<SavedQuery>> {
    state.store.query_list().await
}

#[tauri::command]
pub async fn query_save(state: State<'_, AppState>, input: QueryInput) -> Result<SavedQuery> {
    if input.name.trim().is_empty() {
        return Err(AppError::Invalid("dê um nome para a query".into()));
    }
    let ds = state.store.datasource_get(&input.datasource_id).await?;
    validate_sql(ds.kind, &input.text)?;
    let q = SavedQuery {
        id: input.id.unwrap_or_else(generate_id),
        datasource_id: input.datasource_id,
        name: input.name.trim().to_string(),
        text: input.text,
        params: input.params,
        ttl_seconds: input.ttl_seconds.unwrap_or(300),
        auto_refresh_seconds: input.auto_refresh_seconds.filter(|s| *s > 0),
    };
    state.store.query_upsert(&q).await?;
    Ok(q)
}

#[tauri::command]
pub async fn query_delete(state: State<'_, AppState>, id: String) -> Result<()> {
    state.store.query_delete(&id).await
}

/// Só o parser: devolve a query normalizada ou o motivo da rejeição.
#[tauri::command]
pub async fn query_validate(
    state: State<'_, AppState>,
    datasource_id: String,
    text: String,
) -> Result<Validation> {
    let ds = state.store.datasource_get(&datasource_id).await?;
    let v = validate_sql(ds.kind, &text)?;
    Ok(Validation {
        normalized: v.normalized,
    })
}

/// Valida, consulta o cache e executa uma query salva.
#[tauri::command]
pub async fn query_run(
    state: State<'_, AppState>,
    query_id: String,
    params: Option<Vec<Value>>,
    force: Option<bool>,
) -> Result<QueryResult> {
    let q = state.store.query_get(&query_id).await?;
    let ds = state.store.datasource_get(&q.datasource_id).await?;
    let validated = validate_sql(ds.kind, &q.text)?;
    let params = params.unwrap_or_else(|| {
        q.params
            .iter()
            .map(|p| p.default.clone().unwrap_or(Value::Null))
            .collect()
    });

    let key = cache_key(&ds.id, &validated.normalized, &params);
    let spec = QuerySpec::new(&validated, ds.options.clone());
    let source = state.source(&ds.id).await?;
    let (cached, from_cache) = state
        .cache
        .get_or_run(
            key,
            &ds.id,
            Duration::from_secs(q.ttl_seconds),
            force.unwrap_or(false),
            async { source.query(&spec, &params).await },
        )
        .await?;
    Ok(QueryResult {
        result: cached.result.clone(),
        updated_at: cached.updated_at,
        from_cache,
    })
}

/// Executa um texto ainda não salvo (editor de query). Não usa cache e limita as linhas.
#[tauri::command]
pub async fn query_preview(
    state: State<'_, AppState>,
    datasource_id: String,
    text: String,
    params: Option<Vec<Value>>,
) -> Result<QueryResult> {
    let ds = state.store.datasource_get(&datasource_id).await?;
    let validated = validate_sql(ds.kind, &text)?;
    let mut limits = ds.options.clone();
    limits.max_rows = limits.max_rows.min(PREVIEW_MAX_ROWS);
    let spec = QuerySpec::new(&validated, limits);
    let result = state
        .source(&ds.id)
        .await?
        .query(&spec, &params.unwrap_or_default())
        .await?;
    Ok(QueryResult {
        result,
        updated_at: chrono::Utc::now().timestamp_millis(),
        from_cache: false,
    })
}
