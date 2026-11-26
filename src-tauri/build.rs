/// Comandos IPC do app. Listá-los aqui faz o Tauri gerar as permissões `allow-*` e
/// bloquear qualquer comando que não esteja liberado numa capability (ver `capabilities/`).
const COMMANDS: &[&str] = &[
    "app_info",
    "datasource_list",
    "datasource_save",
    "datasource_delete",
    "datasource_test",
    "datasource_schema",
    "query_list",
    "query_save",
    "query_delete",
    "query_validate",
    "query_run",
    "query_preview",
    "dashboard_list",
    "dashboard_get",
    "dashboard_save",
    "dashboard_delete",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("falha no build do tauri");
}
