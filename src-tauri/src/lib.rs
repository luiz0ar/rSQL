mod commands;
mod state;

use state::AppState;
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
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::list_connections,
            commands::save_connection,
            commands::connect,
            commands::execute,
            commands::cancel,
        ])
        .run(tauri::generate_context!());

    if let Err(err) = result {
        error!(error = %err, "error while running rSQL");
    }
}
