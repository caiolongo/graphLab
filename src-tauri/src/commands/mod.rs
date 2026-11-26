//! Comandos IPC. São a única porta do frontend para o backend; credenciais nunca saem daqui.

pub mod dashboard;
pub mod datasource;
pub mod query;

use serde::Serialize;
use tauri::State;

use crate::state::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    secret_backend: &'static str,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        secret_backend: state.secrets.backend_name(),
    }
}
