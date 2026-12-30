use db_core::{AppError, DbError, QueryResult, Session};
use tauri::State;
use tracing::info;

use crate::state::{AppState, ConnectionSummary, SaveConnectionInput, ValidatedConnection};

/// Lists all saved connections from disk without passwords.
#[tauri::command]
pub async fn list_connections(
    state: State<'_, AppState>,
) -> Result<Vec<ConnectionSummary>, AppError> {
    state.store.load_all().map_err(|err| AppError::from(&err))
}

/// Tests connectivity and credentials without persisting anything or changing the active session.
#[tauri::command]
pub async fn test_connection(input: SaveConnectionInput) -> Result<(), AppError> {
    let validated =
        ValidatedConnection::try_from_input(input).map_err(|err| AppError::from(&err))?;
    let _session = Session::connect(validated.to_config())
        .await
        .map_err(|err| AppError::from(&err))?;
    info!("connection test succeeded");
    Ok(())
}

/// Validates credentials against MySQL, persists metadata to JSON and password to Credential Manager,
/// and caches the verified session for the immediately following `connect(id)` call.
#[tauri::command]
pub async fn save_connection(
    input: SaveConnectionInput,
    state: State<'_, AppState>,
) -> Result<String, AppError> {
    let validated =
        ValidatedConnection::try_from_input(input).map_err(|err| AppError::from(&err))?;

    // Verify live connectivity before persisting so broken credentials are never saved.
    let session = Session::connect(validated.to_config())
        .await
        .map_err(|err| AppError::from(&err))?;

    let id = validated.summary.id.clone();
    state
        .store
        .save(validated.summary, &validated.password)
        .map_err(|err| AppError::from(&err))?;

    *state.pending_session.lock().await = Some((id.clone(), session));
    info!(connection_id = %id, "verified and saved connection");
    Ok(id)
}

/// Connects to a previously saved connection by ID and makes it the active session.
#[tauri::command]
pub async fn connect(id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    let pending = {
        let mut guard = state.pending_session.lock().await;
        if guard
            .as_ref()
            .is_some_and(|(pending_id, _)| *pending_id == id)
        {
            guard.take().map(|(_, session)| session)
        } else {
            None
        }
    };

    let session = if let Some(verified) = pending {
        verified
    } else {
        let config = state
            .store
            .load_config(&id)
            .map_err(|err| AppError::from(&err))?
            .ok_or_else(|| AppError {
                code: None,
                message: "connection not found".to_owned(),
            })?;

        Session::connect(config)
            .await
            .map_err(|err| AppError::from(&err))?
    };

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
