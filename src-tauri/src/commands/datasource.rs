use std::time::Instant;

use tauri::State;

use crate::error::{AppError, Result};
use crate::models::{DataSource, DataSourceInput, Schema, TestReport};
use crate::state::AppState;
use crate::store::generate_id;

#[tauri::command]
pub async fn datasource_list(state: State<'_, AppState>) -> Result<Vec<DataSource>> {
    state.store.datasource_list().await
}

#[tauri::command]
pub async fn datasource_save(
    state: State<'_, AppState>,
    input: DataSourceInput,
) -> Result<DataSource> {
    if input.name.trim().is_empty() {
        return Err(AppError::Invalid("dê um nome para a conexão".into()));
    }
    let existing = match &input.id {
        Some(id) => Some(state.store.datasource_get(id).await?),
        None => None,
    };
    let id = input.id.clone().unwrap_or_else(generate_id);

    let mut credential_id = existing.as_ref().and_then(|d| d.credential_id.clone());
    match input.password.as_deref() {
        None => {}
        Some("") => {
            if let Some(cid) = credential_id.take() {
                state.secrets.delete(&cid)?;
            }
        }
        Some(password) => {
            let cid = credential_id
                .clone()
                .unwrap_or_else(|| format!("datasource:{id}"));
            state.secrets.set(&cid, password)?;
            credential_id = Some(cid);
        }
    }

    let ds = DataSource {
        id: id.clone(),
        name: input.name.trim().to_string(),
        kind: input.kind,
        host: input.host,
        port: input.port,
        database: input.database,
        username: input.username,
        has_password: credential_id.is_some(),
        credential_id,
        options: input.options,
        cache_to_disk: input.cache_to_disk,
    };
    state.store.datasource_upsert(&ds).await?;
    state.drop_source(&id).await;
    Ok(ds)
}

#[tauri::command]
pub async fn datasource_delete(state: State<'_, AppState>, id: String) -> Result<()> {
    let ds = state.store.datasource_get(&id).await?;
    state.drop_source(&id).await;
    if let Some(cid) = &ds.credential_id {
        state.secrets.delete(cid)?;
    }
    state.store.datasource_delete(&id).await
}

/// Conecta, lê o schema e verifica se o usuário pode escrever (para recomendar um usuário
/// read-only na interface).
#[tauri::command]
pub async fn datasource_test(state: State<'_, AppState>, id: String) -> Result<TestReport> {
    let started = Instant::now();
    let source = state.source(&id).await?;
    source.test().await?;
    let schema = source.schema().await?;
    let can_write = source.check_write_permission().await?;
    Ok(TestReport {
        ok: true,
        can_write,
        table_count: schema.tables.len(),
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

#[tauri::command]
pub async fn datasource_schema(state: State<'_, AppState>, id: String) -> Result<Schema> {
    state.source(&id).await?.schema().await
}
