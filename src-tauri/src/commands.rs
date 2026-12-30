use std::collections::HashSet;

use db_core::{AppError, DbError, QueryResult, Session, TableDetails, TableSummary};
use secrecy::SecretString;
use tauri::State;
use tracing::info;

use crate::importers::{
    ImportCommitResult, ImportPreviewResponse, ImportSource, parse_import_content,
};
use crate::state::{
    AppState, ConnectionSummary, SaveConnectionInput, TestConnectionInput, UpdateConnectionInput,
    ValidatedConnection,
};

/// Lists all saved connections from disk without passwords.
#[tauri::command]
pub async fn list_connections(
    state: State<'_, AppState>,
) -> Result<Vec<ConnectionSummary>, AppError> {
    state.store.load_all().map_err(|err| AppError::from(&err))
}

/// Tests connectivity and credentials without persisting anything or changing the active session.
///
/// When editing an existing connection (`id: Some(...)`) and leaving `password` as `None`,
/// resolves the stored secret from Windows Credential Manager.
#[tauri::command]
pub async fn test_connection(
    input: TestConnectionInput,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let resolved_password = match (input.password, input.id.as_deref()) {
        (Some(pw), _) => pw,
        (None, Some(id)) => state
            .store
            .get_password(id)
            .map_err(|err| AppError::from(&err))?,
        (None, None) => SecretString::from(String::new()),
    };

    let validated = ValidatedConnection::build(
        input.id.unwrap_or_default(),
        input.engine,
        &input.name,
        &input.host,
        input.port,
        &input.user,
        resolved_password,
        input.database,
        input.use_ssl,
    )
    .map_err(|err| AppError::from(&err))?;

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

    let config = validated.to_config();
    let session = Session::connect(config.clone())
        .await
        .map_err(|err| AppError::from(&err))?;

    let id = validated.summary.id.clone();
    state
        .store
        .save(validated.summary, &validated.password)
        .map_err(|err| AppError::from(&err))?;

    *state.pending_session.lock().await = Some((id.clone(), config, session));
    info!(connection_id = %id, "verified and saved connection");
    Ok(id)
}

/// Verifies updated connection settings against MySQL, persists metadata (and optional new password),
/// and caches the verified session for the immediately following `connect(id)` call.
#[tauri::command]
pub async fn update_connection(
    input: UpdateConnectionInput,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let new_password = input.password;
    let effective_password = match &new_password {
        Some(pw) => pw.clone(),
        None => state
            .store
            .get_password(&input.id)
            .map_err(|err| AppError::from(&err))?,
    };

    let validated = ValidatedConnection::build(
        input.id.clone(),
        input.engine,
        &input.name,
        &input.host,
        input.port,
        &input.user,
        effective_password,
        input.database,
        input.use_ssl,
    )
    .map_err(|err| AppError::from(&err))?;

    let config = validated.to_config();
    let session = Session::connect(config.clone())
        .await
        .map_err(|err| AppError::from(&err))?;

    state
        .store
        .update(validated.summary, new_password.as_ref())
        .map_err(|err| AppError::from(&err))?;

    *state.pending_session.lock().await = Some((input.id.clone(), config, session));
    info!(connection_id = %input.id, "verified and updated connection");
    Ok(())
}

/// Deletes a saved connection from JSON and Windows Credential Manager.
///
/// Clears the active session if the deleted connection was currently active.
#[tauri::command]
pub async fn delete_connection(id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    state
        .store
        .delete(&id)
        .map_err(|err| AppError::from(&err))?;

    let mut active_id = state.active_connection_id.lock().await;
    if active_id.as_deref() == Some(id.as_str()) {
        *active_id = None;
        *state.active_config.lock().await = None;
        *state.active_cancel.lock().await = None;
        *state.active_session.lock().await = None;
        *state.metadata_session.lock().await = None;
    }

    let mut pending = state.pending_session.lock().await;
    if pending.as_ref().is_some_and(|(pid, _, _)| pid == &id) {
        *pending = None;
    }

    info!(connection_id = %id, "deleted connection");
    Ok(())
}

/// Permanently deletes all saved connections, Windows Credential Manager secrets,
/// `connections.json`, and clears any active/pending database sessions.
#[tauri::command]
pub async fn clear_all_data(state: State<'_, AppState>) -> Result<(), AppError> {
    state
        .store
        .clear_all()
        .map_err(|err| AppError::from(&err))?;

    *state.active_connection_id.lock().await = None;
    *state.active_config.lock().await = None;
    *state.active_cancel.lock().await = None;
    *state.active_session.lock().await = None;
    *state.metadata_session.lock().await = None;
    *state.pending_session.lock().await = None;
    state.pending_import.lock().await.clear();

    info!("cleared all local connection metadata, credentials, and active sessions");
    Ok(())
}

/// Parses third-party connection settings, enforces fail-fast engine validation, stores
/// parsed candidates (including any inline passwords) in Rust memory, and returns only
/// sanitized preview metadata (never passwords) to the frontend.
#[tauri::command]
pub async fn preview_import_connections(
    content: String,
    source: Option<ImportSource>,
    state: State<'_, AppState>,
) -> Result<ImportPreviewResponse, AppError> {
    let source_hint = source.unwrap_or_default();
    let (detected_source, candidates) =
        parse_import_content(&content, source_hint).map_err(|err| AppError::from(&err))?;

    let existing = state.store.load_all().map_err(|err| AppError::from(&err))?;
    let previews = candidates
        .iter()
        .map(|candidate| candidate.to_preview(&existing))
        .collect();

    *state.pending_import.lock().await = candidates;
    info!(?detected_source, "parsed third-party import preview");
    Ok(ImportPreviewResponse {
        detected_source,
        candidates: previews,
    })
}

/// Persists the user-selected candidates from the most recent `preview_import_connections`
/// call and clears the temporary in-memory import buffer.
#[tauri::command]
pub async fn commit_import_connections(
    selected_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<ImportCommitResult, AppError> {
    let selected_set: HashSet<String> = selected_ids.into_iter().collect();
    if selected_set.is_empty() {
        return Ok(ImportCommitResult {
            imported_count: 0,
            needing_password_count: 0,
        });
    }

    let pending = {
        let mut guard = state.pending_import.lock().await;
        std::mem::take(&mut *guard)
    };

    let items: Vec<_> = pending
        .into_iter()
        .filter(|candidate| selected_set.contains(&candidate.temp_id))
        .map(crate::importers::ParsedCandidate::into_persisted)
        .collect();

    let needing_password_count = items.iter().filter(|(_, pw)| pw.is_none()).count();
    let imported_count = state
        .store
        .save_batch(items)
        .map_err(|err| AppError::from(&err))?;

    info!(
        imported_count,
        needing_password_count, "committed imported connections"
    );
    Ok(ImportCommitResult {
        imported_count,
        needing_password_count,
    })
}

/// Clears any staged import candidates (including inline secrets) from Rust memory.
#[tauri::command]
pub async fn clear_pending_import(state: State<'_, AppState>) -> Result<(), AppError> {
    state.pending_import.lock().await.clear();
    Ok(())
}

/// Connects to a previously saved connection by ID and makes it the active session.
#[tauri::command]
pub async fn connect(id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    let pending = {
        let mut guard = state.pending_session.lock().await;
        if guard
            .as_ref()
            .is_some_and(|(pending_id, _, _)| *pending_id == id)
        {
            guard.take().map(|(_, config, session)| (config, session))
        } else {
            None
        }
    };

    let (config, session) = if let Some(verified) = pending {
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

        let session = Session::connect(config.clone())
            .await
            .map_err(|err| AppError::from(&err))?;
        (config, session)
    };

    let cancel_handle = session.cancel_handle();
    *state.active_cancel.lock().await = Some(cancel_handle);
    *state.active_session.lock().await = Some(session);
    *state.metadata_session.lock().await = None;
    *state.active_config.lock().await = Some(config);
    *state.active_connection_id.lock().await = Some(id.clone());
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

/// Opens or reuses the dedicated stateless metadata session for schema/table browsing.
///
/// Unlike `active_session` (which holds user transactions and temp tables and is never
/// reconnected silently), `metadata_session` is read-only and isolated from query state.
async fn ensure_metadata_session(
    state: &AppState,
) -> Result<tokio::sync::MutexGuard<'_, Option<Session>>, AppError> {
    let mut guard = state.metadata_session.lock().await;
    if guard.is_none() {
        let config = state
            .active_config
            .lock()
            .await
            .clone()
            .ok_or_else(|| AppError {
                code: None,
                message: "no active connection".to_owned(),
            })?;
        let session = Session::connect(config)
            .await
            .map_err(|err| AppError::from(&err))?;
        *guard = Some(session);
    }
    Ok(guard)
}

/// Lists all databases visible to the active connection using the dedicated metadata session.
#[tauri::command]
pub async fn list_databases(state: State<'_, AppState>) -> Result<Vec<String>, AppError> {
    let mut guard = ensure_metadata_session(&state).await?;
    let Some(session) = guard.as_mut() else {
        return Err(AppError {
            code: None,
            message: "no active connection".to_owned(),
        });
    };
    session
        .list_databases()
        .await
        .map_err(|err| AppError::from(&err))
}

/// Lists all tables and views in `database` using the dedicated metadata session.
#[tauri::command]
pub async fn list_tables(
    database: String,
    state: State<'_, AppState>,
) -> Result<Vec<TableSummary>, AppError> {
    let mut guard = ensure_metadata_session(&state).await?;
    let Some(session) = guard.as_mut() else {
        return Err(AppError {
            code: None,
            message: "no active connection".to_owned(),
        });
    };
    session
        .list_tables(&database)
        .await
        .map_err(|err| AppError::from(&err))
}

/// Describes columns and indexes for `database.table` using the dedicated metadata session.
#[tauri::command]
pub async fn describe_table(
    database: String,
    table: String,
    state: State<'_, AppState>,
) -> Result<TableDetails, AppError> {
    let mut guard = ensure_metadata_session(&state).await?;
    let Some(session) = guard.as_mut() else {
        return Err(AppError {
            code: None,
            message: "no active connection".to_owned(),
        });
    };
    session
        .describe_table(&database, &table)
        .await
        .map_err(|err| AppError::from(&err))
}

/// Previews up to 1000 rows of `database.table` using the dedicated metadata session.
#[tauri::command]
pub async fn preview_table(
    database: String,
    table: String,
    state: State<'_, AppState>,
) -> Result<QueryResult, AppError> {
    let mut guard = ensure_metadata_session(&state).await?;
    let Some(session) = guard.as_mut() else {
        return Err(AppError {
            code: None,
            message: "no active connection".to_owned(),
        });
    };
    session
        .preview_table(&database, &table)
        .await
        .map_err(|err| AppError::from(&err))
}
