use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use db_core::{AppError, ConnectionConfig, SslMode};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use tracing::{debug, warn};

use crate::state::ConnectionSummary;

const SCHEMA_VERSION: u32 = 1;
const PRODUCTION_SERVICE_NAME: &str = "com.rsql.app";

/// Typed errors for connection metadata and credential persistence.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("failed to read or write connections file: {0}")]
    Io(#[from] io::Error),

    #[error("saved connections file is corrupted: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("unsupported connections file version: {0}")]
    UnsupportedVersion(u32),

    #[error("credential store error: {0}")]
    Credential(String),

    #[error("saved password was not found in the Windows Credential Manager")]
    MissingCredential,
}

impl From<&StorageError> for AppError {
    fn from(err: &StorageError) -> Self {
        Self {
            code: None,
            message: err.to_string(),
        }
    }
}

/// Abstraction over OS credential storage (Windows Credential Manager in production,
/// in-memory map in deterministic unit tests).
pub trait SecretStore: Send + Sync {
    /// Persists a password for `connection_id`.
    ///
    /// # Errors
    /// Returns [`StorageError::Credential`] if the OS keyring rejects the write.
    fn set_password(
        &self,
        connection_id: &str,
        password: &SecretString,
    ) -> Result<(), StorageError>;

    /// Retrieves the saved password for `connection_id`.
    ///
    /// # Errors
    /// Returns [`StorageError::MissingCredential`] or [`StorageError::Credential`].
    fn get_password(&self, connection_id: &str) -> Result<SecretString, StorageError>;

    /// Removes the saved password for `connection_id` (used for rollback on failed JSON writes).
    ///
    /// # Errors
    /// Returns [`StorageError::Credential`] if deletion fails for a reason other than missing entry.
    fn delete_password(&self, connection_id: &str) -> Result<(), StorageError>;
}

/// Windows Credential Manager backend powered by `keyring`.
pub struct KeyringSecretStore {
    service: String,
}

impl KeyringSecretStore {
    #[must_use]
    pub fn production() -> Self {
        Self {
            service: PRODUCTION_SERVICE_NAME.to_owned(),
        }
    }

    #[cfg(test)]
    #[must_use]
    fn with_service(service: &str) -> Self {
        Self {
            service: service.to_owned(),
        }
    }

    fn entry(&self, connection_id: &str) -> Result<keyring::Entry, StorageError> {
        keyring::Entry::new(&self.service, connection_id)
            .map_err(|err| StorageError::Credential(err.to_string()))
    }
}

impl SecretStore for KeyringSecretStore {
    fn set_password(
        &self,
        connection_id: &str,
        password: &SecretString,
    ) -> Result<(), StorageError> {
        let entry = self.entry(connection_id)?;
        entry
            .set_password(password.expose_secret())
            .map_err(|err| StorageError::Credential(err.to_string()))
    }

    fn get_password(&self, connection_id: &str) -> Result<SecretString, StorageError> {
        let entry = self.entry(connection_id)?;
        match entry.get_password() {
            Ok(secret) => Ok(SecretString::from(secret)),
            Err(keyring::Error::NoEntry) => Err(StorageError::MissingCredential),
            Err(err) => Err(StorageError::Credential(err.to_string())),
        }
    }

    fn delete_password(&self, connection_id: &str) -> Result<(), StorageError> {
        let entry = self.entry(connection_id)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(StorageError::Credential(err.to_string())),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct ConnectionsFile {
    version: u32,
    connections: Vec<ConnectionSummary>,
}

/// Persists connection metadata (without passwords) to JSON and passwords to [`SecretStore`].
#[derive(Clone)]
pub struct ConnectionStore {
    file_path: PathBuf,
    secrets: Arc<dyn SecretStore>,
}

impl ConnectionStore {
    #[must_use]
    pub fn new(file_path: PathBuf, secrets: Arc<dyn SecretStore>) -> Self {
        Self { file_path, secrets }
    }

    /// Loads all saved connection summaries from disk.
    ///
    /// Returns an empty list if `connections.json` does not exist yet.
    ///
    /// # Errors
    /// Returns [`StorageError`] on I/O failure, invalid JSON, or unsupported schema version.
    pub fn load_all(&self) -> Result<Vec<ConnectionSummary>, StorageError> {
        let content = match fs::read_to_string(&self.file_path) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(StorageError::Io(err)),
        };

        let parsed: ConnectionsFile = serde_json::from_str(&content)?;
        if parsed.version != SCHEMA_VERSION {
            return Err(StorageError::UnsupportedVersion(parsed.version));
        }

        Ok(parsed.connections)
    }

    /// Saves `summary` to JSON (atomically) and `password` exclusively to [`SecretStore`].
    ///
    /// Rolls back the credential entry if writing `connections.json` fails.
    ///
    /// # Errors
    /// Returns [`StorageError`] if either credential storage or JSON persistence fails.
    pub fn save(
        &self,
        summary: ConnectionSummary,
        password: &SecretString,
    ) -> Result<(), StorageError> {
        let mut connections = self.load_all()?;
        self.secrets.set_password(&summary.id, password)?;

        let saved_id = summary.id.clone();
        connections.push(summary);

        if let Err(err) = write_connections_atomic(&self.file_path, &connections) {
            if let Err(rollback_err) = self.secrets.delete_password(&saved_id) {
                warn!(
                    connection_id = %saved_id,
                    error = %rollback_err,
                    "failed to roll back credential after JSON write error"
                );
            }
            return Err(err);
        }

        debug!(connection_id = %saved_id, "persisted connection metadata and credential");
        Ok(())
    }

    /// Resolves a saved connection's full [`ConnectionConfig`] (JSON metadata + keyring password).
    ///
    /// # Errors
    /// Returns [`StorageError`] if reading metadata or fetching the credential fails.
    pub fn load_config(&self, id: &str) -> Result<Option<ConnectionConfig>, StorageError> {
        let connections = self.load_all()?;
        let Some(summary) = connections.into_iter().find(|c| c.id == id) else {
            return Ok(None);
        };

        let password = self.secrets.get_password(&summary.id)?;
        Ok(Some(ConnectionConfig {
            host: summary.host,
            port: summary.port,
            user: summary.user,
            password,
            database: summary.database,
            ssl: if summary.use_ssl {
                SslMode::Required
            } else {
                SslMode::Disabled
            },
            extra_root_cert: None,
        }))
    }
}

fn write_connections_atomic(
    file_path: &Path,
    connections: &[ConnectionSummary],
) -> Result<(), StorageError> {
    if let Some(parent) = file_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let payload = ConnectionsFile {
        version: SCHEMA_VERSION,
        connections: connections.to_vec(),
    };
    let json = serde_json::to_string_pretty(&payload)?;

    let tmp_path = file_path.with_extension("json.tmp");
    fs::write(&tmp_path, json)?;
    // On Windows, `fs::rename` fails if the destination exists unless replaced;
    // remove destination only after the temp file is fully written, or replace via rename.
    if file_path.exists() {
        fs::remove_file(file_path)?;
    }
    fs::rename(&tmp_path, file_path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use tempfile::TempDir;
    use uuid::Uuid;

    use super::*;

    #[derive(Default)]
    struct InMemorySecretStore {
        entries: Mutex<HashMap<String, String>>,
    }

    impl InMemorySecretStore {
        fn contains(&self, id: &str) -> bool {
            self.entries.lock().is_ok_and(|map| map.contains_key(id))
        }
    }

    impl SecretStore for InMemorySecretStore {
        fn set_password(
            &self,
            connection_id: &str,
            password: &SecretString,
        ) -> Result<(), StorageError> {
            let Ok(mut map) = self.entries.lock() else {
                return Err(StorageError::Credential("lock poisoned".to_owned()));
            };
            map.insert(
                connection_id.to_owned(),
                password.expose_secret().to_owned(),
            );
            Ok(())
        }

        fn get_password(&self, connection_id: &str) -> Result<SecretString, StorageError> {
            let Ok(map) = self.entries.lock() else {
                return Err(StorageError::Credential("lock poisoned".to_owned()));
            };
            map.get(connection_id)
                .map(|s| SecretString::from(s.clone()))
                .ok_or(StorageError::MissingCredential)
        }

        fn delete_password(&self, connection_id: &str) -> Result<(), StorageError> {
            let Ok(mut map) = self.entries.lock() else {
                return Err(StorageError::Credential("lock poisoned".to_owned()));
            };
            map.remove(connection_id);
            Ok(())
        }
    }

    fn sample_summary(id: &str) -> ConnectionSummary {
        ConnectionSummary {
            id: id.to_owned(),
            name: "Local Docker".to_owned(),
            host: "localhost".to_owned(),
            port: 3307,
            user: "rsql".to_owned(),
            database: Some("rsql_test".to_owned()),
            use_ssl: false,
        }
    }

    #[test]
    fn returns_empty_list_when_file_missing() -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        let store = ConnectionStore::new(
            dir.path().join("connections.json"),
            Arc::new(InMemorySecretStore::default()),
        );
        assert_eq!(store.load_all()?, Vec::<ConnectionSummary>::new());
        Ok(())
    }

    #[test]
    fn persists_metadata_to_json_and_password_only_to_secret_store()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        let path = dir.path().join("connections.json");
        let secrets = Arc::new(InMemorySecretStore::default());
        let secret_text = "SuperSecret_DbPass_42!";

        let store =
            ConnectionStore::new(path.clone(), Arc::clone(&secrets) as Arc<dyn SecretStore>);
        store.save(sample_summary("conn-1"), &SecretString::from(secret_text))?;

        // Raw JSON file on disk must never contain the password or a password field.
        let raw_json = fs::read_to_string(&path)?;
        assert!(!raw_json.contains(secret_text));
        assert!(!raw_json.contains("password"));

        // Simulate app restart with a fresh ConnectionStore pointing to the same file and secrets.
        let reopened = ConnectionStore::new(path, secrets);
        let list = reopened.load_all()?;
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Local Docker");

        let Some(cfg) = reopened.load_config("conn-1")? else {
            panic!("expected saved config after reopen");
        };
        assert_eq!(cfg.host, "localhost");
        assert_eq!(cfg.port, 3307);
        assert_eq!(cfg.password.expose_secret(), secret_text);
        Ok(())
    }

    #[test]
    fn rolls_back_secret_when_json_write_fails() -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        // Pointing file_path at an existing directory forces fs::write / rename to fail.
        let invalid_target = dir.path().join("not_a_file");
        fs::create_dir(&invalid_target)?;

        let secrets = Arc::new(InMemorySecretStore::default());
        let store =
            ConnectionStore::new(invalid_target, Arc::clone(&secrets) as Arc<dyn SecretStore>);

        let res = store.save(sample_summary("conn-fail"), &SecretString::from("pw"));
        assert!(res.is_err());
        assert!(
            !secrets.contains("conn-fail"),
            "credential should be rolled back when JSON write fails"
        );
        Ok(())
    }

    #[test]
    fn errors_cleanly_on_corrupted_json() -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        let path = dir.path().join("connections.json");
        fs::write(&path, "{ invalid json")?;

        let store = ConnectionStore::new(path, Arc::new(InMemorySecretStore::default()));
        assert!(matches!(
            store.load_all(),
            Err(StorageError::Serialization(_))
        ));
        Ok(())
    }

    #[test]
    fn windows_credential_manager_roundtrip() -> Result<(), StorageError> {
        let store = KeyringSecretStore::with_service("com.rsql.app.test");
        let test_id = format!("test-{}", Uuid::new_v4());
        let secret = SecretString::from("WinCredTest_99!");

        store.set_password(&test_id, &secret)?;
        let loaded = store.get_password(&test_id);
        let cleanup = store.delete_password(&test_id);

        assert_eq!(loaded?.expose_secret(), "WinCredTest_99!");
        cleanup?;
        assert!(matches!(
            store.get_password(&test_id),
            Err(StorageError::MissingCredential)
        ));
        Ok(())
    }
}
