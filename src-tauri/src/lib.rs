mod cache;
mod commands;
mod datasource;
mod error;
mod guard;
mod models;
mod secrets;
mod state;
mod store;

use tauri::Manager;

use crate::secrets::Secrets;
use crate::state::AppState;
use crate::store::Store;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // GRAPHLAB_DATA_DIR permite apontar os metadados para um volume (Docker).
            let data_dir: std::path::PathBuf = match std::env::var_os("GRAPHLAB_DATA_DIR") {
                Some(dir) => dir.into(),
                None => app.path().app_data_dir()?,
            };
            std::fs::create_dir_all(&data_dir)?;
            let store =
                tauri::async_runtime::block_on(Store::open(&data_dir.join("graphlab.db")))
                    .map_err(|e| e.to_string())?;
            app.manage(AppState::new(store, Secrets::from_env()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::datasource::datasource_list,
            commands::datasource::datasource_save,
            commands::datasource::datasource_delete,
            commands::datasource::datasource_test,
            commands::datasource::datasource_schema,
            commands::query::query_list,
            commands::query::query_save,
            commands::query::query_delete,
            commands::query::query_validate,
            commands::query::query_run,
            commands::query::query_preview,
            commands::dashboard::dashboard_list,
            commands::dashboard::dashboard_get,
            commands::dashboard::dashboard_save,
            commands::dashboard::dashboard_delete,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o graphlab");
}
