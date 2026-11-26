use tauri::State;

use crate::error::{AppError, Result};
use crate::models::{Dashboard, DashboardSummary};
use crate::state::AppState;

#[tauri::command]
pub async fn dashboard_list(state: State<'_, AppState>) -> Result<Vec<DashboardSummary>> {
    state.store.dashboard_list().await
}

#[tauri::command]
pub async fn dashboard_get(state: State<'_, AppState>, id: String) -> Result<Dashboard> {
    state.store.dashboard_get(&id).await
}

#[tauri::command]
pub async fn dashboard_save(
    state: State<'_, AppState>,
    dashboard: Dashboard,
) -> Result<Dashboard> {
    if dashboard.name.trim().is_empty() {
        return Err(AppError::Invalid("dê um nome para o dashboard".into()));
    }
    state.store.dashboard_save(dashboard).await
}

#[tauri::command]
pub async fn dashboard_delete(state: State<'_, AppState>, id: String) -> Result<()> {
    state.store.dashboard_delete(&id).await
}
