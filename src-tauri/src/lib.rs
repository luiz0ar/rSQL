mod commands;
mod importers;
mod state;
mod storage;

use std::sync::Arc;

use state::AppState;
use storage::{ConnectionStore, KeyringSecretStore};
use tauri::Manager;
use tracing::error;

/// Entry point for the Tauri desktop application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    let result = tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let connections_path = app_data_dir.join("connections.json");
            let store =
                ConnectionStore::new(connections_path, Arc::new(KeyringSecretStore::production()));
            app.manage(AppState::new(store));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_connections,
            commands::test_connection,
            commands::save_connection,
            commands::update_connection,
            commands::delete_connection,
            commands::clear_all_data,
            commands::preview_import_connections,
            commands::commit_import_connections,
            commands::clear_pending_import,
            commands::connect,
            commands::execute,
            commands::cancel,
            commands::list_databases,
            commands::list_tables,
            commands::describe_table,
            commands::preview_table,
        ])
        .run(tauri::generate_context!());

    if let Err(err) = result {
        error!(error = %err, "error while running rSQL");
    }
}
