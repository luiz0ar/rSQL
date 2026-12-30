use std::fmt;

use db_core::{CancelHandle, ConnectionConfig, DatabaseEngine, DbError, Session, SslMode};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::importers::ParsedCandidate;
use crate::storage::ConnectionStore;

/// Public connection metadata persisted to JSON and sent to the frontend (never includes password).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionSummary {
    pub id: String,
    #[serde(default)]
    pub engine: DatabaseEngine,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub database: Option<String>,
    pub use_ssl: bool,
}

/// Input payload for `save_connection` matching SPEC §4 and §6.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveConnectionInput {
    #[serde(default)]
    pub engine: DatabaseEngine,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: SecretString,
    pub database: Option<String>,
    pub use_ssl: bool,
}

impl fmt::Debug for SaveConnectionInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SaveConnectionInput")
            .field("engine", &self.engine)
            .field("name", &self.name)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("password", &"[REDACTED]")
            .field("database", &self.database)
            .field("use_ssl", &self.use_ssl)
            .finish()
    }
}

/// Input payload for `update_connection`.
///
/// When `password` is `None`, the existing password in Windows Credential Manager is preserved.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateConnectionInput {
    pub id: String,
    #[serde(default)]
    pub engine: DatabaseEngine,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: Option<SecretString>,
    pub database: Option<String>,
    pub use_ssl: bool,
}

impl fmt::Debug for UpdateConnectionInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UpdateConnectionInput")
            .field("id", &self.id)
            .field("engine", &self.engine)
            .field("name", &self.name)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("password", &"[REDACTED]")
            .field("database", &self.database)
            .field("use_ssl", &self.use_ssl)
            .finish()
    }
}

/// Input payload for `test_connection`.
///
/// When `id` is `Some` and `password` is `None`, the stored password is resolved from Credential Manager.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestConnectionInput {
    pub id: Option<String>,
    #[serde(default)]
    pub engine: DatabaseEngine,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: Option<SecretString>,
    pub database: Option<String>,
    pub use_ssl: bool,
}

impl fmt::Debug for TestConnectionInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestConnectionInput")
            .field("id", &self.id)
            .field("engine", &self.engine)
            .field("name", &self.name)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("password", &"[REDACTED]")
            .field("database", &self.database)
            .field("use_ssl", &self.use_ssl)
            .finish()
    }
}

/// Validated connection record ready to be tested or persisted.
#[derive(Clone)]
pub struct ValidatedConnection {
    pub summary: ConnectionSummary,
    pub password: SecretString,
}

impl ValidatedConnection {
    /// Builds a validated [`ValidatedConnection`] from `save_connection` IPC input.
    ///
    /// # Errors
    /// Returns [`DbError::InvalidConfig`] when required fields are blank or port is `0`.
    pub fn try_from_input(input: SaveConnectionInput) -> Result<Self, DbError> {
        Self::build(
            Uuid::new_v4().to_string(),
            input.engine,
            &input.name,
            &input.host,
            input.port,
            &input.user,
            input.password,
            input.database,
            input.use_ssl,
        )
    }

    /// Builds a validated [`ValidatedConnection`] with an explicit ID and resolved password.
    ///
    /// # Errors
    /// Returns [`DbError::InvalidConfig`] when required fields are blank or port is `0`.
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        id: String,
        engine: DatabaseEngine,
        name: &str,
        host: &str,
        port: u16,
        user: &str,
        password: SecretString,
        database: Option<String>,
        use_ssl: bool,
    ) -> Result<Self, DbError> {
        let trimmed_name = name.trim().to_owned();
        if trimmed_name.is_empty() {
            return Err(DbError::InvalidConfig("connection name must not be empty"));
        }

        let clean_db = database
            .map(|db| db.trim().to_owned())
            .filter(|db| !db.is_empty());

        let summary = ConnectionSummary {
            id,
            engine,
            name: trimmed_name,
            host: host.trim().to_owned(),
            port,
            user: user.trim().to_owned(),
            database: clean_db,
            use_ssl,
        };

        let validated = Self { summary, password };
        validated.to_config().validate()?;
        Ok(validated)
    }

    #[must_use]
    pub fn to_config(&self) -> ConnectionConfig {
        ConnectionConfig {
            engine: self.summary.engine,
            host: self.summary.host.clone(),
            port: self.summary.port,
            user: self.summary.user.clone(),
            password: self.password.clone(),
            database: self.summary.database.clone(),
            ssl: if self.summary.use_ssl {
                SslMode::Required
            } else {
                SslMode::Disabled
            },
            extra_root_cert: None,
        }
    }
}

/// Shared Tauri application state.
///
/// - `active_session` is exclusively dedicated to user SQL execution (preserving
///   current database, open transactions, session variables, and temp tables) and
///   is never reconnected silently on failure.
/// - `metadata_session` is a separate session dedicated to schema introspection
///   (`list_databases`, `list_tables`, `describe_table`, `preview_table`) so
///   browsing never blocks behind or interferes with user queries/transactions.
/// - `active_cancel` is guarded by its own mutex so `cancel()` runs concurrently
///   while `execute()` holds `active_session`.
pub struct AppState {
    pub store: ConnectionStore,
    pub pending_session: Mutex<Option<(String, ConnectionConfig, Session)>>,
    pub pending_import: Mutex<Vec<ParsedCandidate>>,
    pub active_connection_id: Mutex<Option<String>>,
    pub active_config: Mutex<Option<ConnectionConfig>>,
    pub active_session: Mutex<Option<Session>>,
    pub metadata_session: Mutex<Option<Session>>,
    pub active_cancel: Mutex<Option<CancelHandle>>,
}

impl AppState {
    #[must_use]
    pub fn new(store: ConnectionStore) -> Self {
        Self {
            store,
            pending_session: Mutex::new(None),
            pending_import: Mutex::new(Vec::new()),
            active_connection_id: Mutex::new(None),
            active_config: Mutex::new(None),
            active_session: Mutex::new(None),
            metadata_session: Mutex::new(None),
            active_cancel: Mutex::new(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input() -> SaveConnectionInput {
        SaveConnectionInput {
            engine: DatabaseEngine::MySql,
            name: "Local Docker".to_owned(),
            host: "localhost".to_owned(),
            port: 3307,
            user: "rsql".to_owned(),
            password: SecretString::from("very-secret-password"),
            database: Some("  rsql_test  ".to_owned()),
            use_ssl: false,
        }
    }

    #[test]
    fn validates_and_normalizes_connection_input() {
        let Ok(validated) = ValidatedConnection::try_from_input(sample_input()) else {
            panic!("expected valid connection");
        };
        assert_eq!(validated.summary.name, "Local Docker");
        assert_eq!(validated.summary.database.as_deref(), Some("rsql_test"));
        assert_ne!(validated.summary.id, "");
    }

    #[test]
    fn rejects_blank_connection_name() {
        let mut input = sample_input();
        input.name = "   ".to_owned();
        assert!(matches!(
            ValidatedConnection::try_from_input(input),
            Err(DbError::InvalidConfig(_))
        ));
    }

    #[test]
    fn summary_json_never_contains_password() {
        let Ok(validated) = ValidatedConnection::try_from_input(sample_input()) else {
            panic!("expected valid connection");
        };
        let Ok(json) = serde_json::to_string(&validated.summary) else {
            panic!("failed to serialize summary");
        };
        assert!(!json.contains("very-secret-password"));
        assert!(!json.contains("password"));
    }

    #[test]
    fn input_debug_redacts_password() {
        let rendered = format!("{:?}", sample_input());
        assert!(!rendered.contains("very-secret-password"));
        assert!(rendered.contains("[REDACTED]"));
    }
}
