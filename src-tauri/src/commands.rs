use db_core::{AppError, DbError, QueryResult, Session};
use tauri::State;
use tracing::info;

use crate::state::{AppState, ConnectionSummary, SaveConnectionInput, StoredConnection};

/// Lists all saved connections without passwords.
#[tauri::command]
pub async fn list_connections(
    state: State<'_, AppState>,
) -> Result<Vec<ConnectionSummary>, AppError> {
    let connections = state.connections.lock().await;
    Ok(connections.iter().map(|c| c.summary.clone()).collect())
}

/// Validates and stores a connection, returning its generated ID.
#[tauri::command]
pub async fn save_connection(
    input: SaveConnectionInput,
    state: State<'_, AppState>,
) -> Result<String, AppError> {
    let stored = StoredConnection::try_from_input(input).map_err(|err| AppError::from(&err))?;
    let id = stored.summary.id.clone();
    state.connections.lock().await.push(stored);
    info!(connection_id = %id, "saved connection in memory");
    Ok(id)
}

/// Connects to a previously saved connection by ID and makes it the active session.
#[tauri::command]
pub async fn connect(id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    let config = {
        let connections = state.connections.lock().await;
        let Some(found) = connections.iter().find(|c| c.summary.id == id) else {
            return Err(AppError {
                code: None,
                message: "connection not found".to_owned(),
            });
        };
        found.to_config()
    };

    let session = Session::connect(config)
        .await
        .map_err(|err| AppError::from(&err))?;
    let cancel_handle = session.cancel_handle();

    *state.active_cancel.lock().await = Some(cancel_handle);
    *state.active_session.lock().await = Some(session);
    info!(connection_id = %id, "active session connected");
    Ok(())
}

/// Executes a single SQL statement on the active session.
#[tauri::command]
pub async fn execute(sql: String, state: State<'_, AppState>) -> Result<QueryResult, AppError> {
    let mut guard = state.active_session.lock().await;
    let Some(session) = guard.as_mut() else {
        return Err(AppError {
            code: None,
            message: "no active connection".to_owned(),
        });
    };

    session
        .execute(&sql)
        .await
        .map_err(|err| AppError::from(&err))
}

/// Cancels the currently running statement on the active session, if any.
#[tauri::command]
pub async fn cancel(state: State<'_, AppState>) -> Result<(), AppError> {
    let handle = state.active_cancel.lock().await.clone();
    let Some(handle) = handle else {
        return Err(AppError::from(&DbError::InvalidConfig(
            "no active connection",
        )));
    };
    handle.cancel().await.map_err(|err| AppError::from(&err))
}
