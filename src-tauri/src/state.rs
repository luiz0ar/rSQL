use std::fmt;

use db_core::{CancelHandle, ConnectionConfig, DbError, Session, SslMode};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use uuid::Uuid;

/// Public connection metadata sent to the frontend (never includes the password).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionSummary {
    pub id: String,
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
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub database: Option<String>,
    pub use_ssl: bool,
}

impl fmt::Debug for SaveConnectionInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SaveConnectionInput")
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

/// Internal connection record kept in memory for Delivery 2.
/// Delivery 3 persists metadata to JSON and moves `password` to Windows Credential Manager.
#[derive(Clone)]
pub struct StoredConnection {
    pub summary: ConnectionSummary,
    pub password: SecretString,
}

impl StoredConnection {
    /// Builds a validated [`StoredConnection`] from IPC input.
    ///
    /// # Errors
    /// Returns [`DbError::InvalidConfig`] when required fields are blank or port is `0`.
    pub fn try_from_input(input: SaveConnectionInput) -> Result<Self, DbError> {
        let name = input.name.trim().to_owned();
        if name.is_empty() {
            return Err(DbError::InvalidConfig("connection name must not be empty"));
        }

        let database = input
            .database
            .map(|db| db.trim().to_owned())
            .filter(|db| !db.is_empty());

        let summary = ConnectionSummary {
            id: Uuid::new_v4().to_string(),
            name,
            host: input.host.trim().to_owned(),
            port: input.port,
            user: input.user.trim().to_owned(),
            database,
            use_ssl: input.use_ssl,
        };

        let stored = Self {
            summary,
            password: SecretString::from(input.password),
        };
        stored.to_config().validate()?;
        Ok(stored)
    }

    #[must_use]
    pub fn to_config(&self) -> ConnectionConfig {
        ConnectionConfig {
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
/// `active_cancel` is guarded by its own mutex so `cancel()` can run concurrently
/// while `execute()` holds `active_session`.
#[derive(Default)]
pub struct AppState {
    pub connections: Mutex<Vec<StoredConnection>>,
    pub active_session: Mutex<Option<Session>>,
    pub active_cancel: Mutex<Option<CancelHandle>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_input() -> SaveConnectionInput {
        SaveConnectionInput {
            name: "Local Docker".to_owned(),
            host: "localhost".to_owned(),
            port: 3307,
            user: "rsql".to_owned(),
            password: "very-secret-password".to_owned(),
            database: Some("  rsql_test  ".to_owned()),
            use_ssl: false,
        }
    }

    #[test]
    fn validates_and_normalizes_connection_input() {
        let Ok(stored) = StoredConnection::try_from_input(sample_input()) else {
            panic!("expected valid connection");
        };
        assert_eq!(stored.summary.name, "Local Docker");
        assert_eq!(stored.summary.database.as_deref(), Some("rsql_test"));
        assert_ne!(stored.summary.id, "");
    }

    #[test]
    fn rejects_blank_connection_name() {
        let mut input = sample_input();
        input.name = "   ".to_owned();
        assert!(matches!(
            StoredConnection::try_from_input(input),
            Err(DbError::InvalidConfig(_))
        ));
    }

    #[test]
    fn summary_json_never_contains_password() {
        let Ok(stored) = StoredConnection::try_from_input(sample_input()) else {
            panic!("expected valid connection");
        };
        let Ok(json) = serde_json::to_string(&stored.summary) else {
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
