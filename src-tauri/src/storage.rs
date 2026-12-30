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

    #[error("saved password was not found in the credential store")]
    MissingCredential,

    #[error("connection not found")]
    NotFound,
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

    /// Removes the saved password for `connection_id`.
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

    /// Retrieves the stored password for `connection_id` from [`SecretStore`].
    ///
    /// # Errors
    /// Returns [`StorageError::MissingCredential`] or [`StorageError::Credential`].
    pub fn get_password(&self, connection_id: &str) -> Result<SecretString, StorageError> {
        self.secrets.get_password(connection_id)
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

    /// Saves a batch of imported connections atomically to JSON and writes any provided
    /// non-empty passwords to [`SecretStore`].
    ///
    /// Connections with `password: None` have no credential entry written (so connecting to
    /// them later triggers [`StorageError::MissingCredential`] and prompts the user).
    /// Rolls back all newly written credentials if writing `connections.json` fails.
    ///
    /// # Errors
    /// Returns [`StorageError`] if credential storage or atomic JSON persistence fails.
    pub fn save_batch(
        &self,
        items: Vec<(ConnectionSummary, Option<SecretString>)>,
    ) -> Result<usize, StorageError> {
        if items.is_empty() {
            return Ok(0);
        }

        let mut connections = self.load_all()?;
        let mut written_secret_ids: Vec<String> = Vec::new();

        for (summary, password) in &items {
            if let Some(secret) = password {
                if let Err(err) = self.secrets.set_password(&summary.id, secret) {
                    for rollback_id in &written_secret_ids {
                        if let Err(rollback_err) = self.secrets.delete_password(rollback_id) {
                            warn!(
                                connection_id = %rollback_id,
                                error = %rollback_err,
                                "failed to roll back imported credential after secret store error"
                            );
                        }
                    }
                    return Err(err);
                }
                written_secret_ids.push(summary.id.clone());
            }
        }

        let imported_count = items.len();
        for (summary, _) in items {
            connections.push(summary);
        }

        if let Err(err) = write_connections_atomic(&self.file_path, &connections) {
            for rollback_id in &written_secret_ids {
                if let Err(rollback_err) = self.secrets.delete_password(rollback_id) {
                    warn!(
                        connection_id = %rollback_id,
                        error = %rollback_err,
                        "failed to roll back imported credential after JSON write error"
                    );
                }
            }
            return Err(err);
        }

        debug!(
            imported_count,
            with_password = written_secret_ids.len(),
            "persisted imported connection batch"
        );
        Ok(imported_count)
    }

    /// Updates an existing connection's metadata and optionally replaces its stored password.
    ///
    /// If `new_password` is `Some`, updates [`SecretStore`] first and rolls back to the
    /// previous password if writing `connections.json` fails.
    ///
    /// # Errors
    /// Returns [`StorageError::NotFound`] if the connection ID does not exist, or [`StorageError`]
    /// on credential/IO failure.
    pub fn update(
        &self,
        summary: ConnectionSummary,
        new_password: Option<&SecretString>,
    ) -> Result<(), StorageError> {
        let mut connections = self.load_all()?;
        let Some(slot) = connections.iter_mut().find(|c| c.id == summary.id) else {
            return Err(StorageError::NotFound);
        };

        let conn_id = summary.id.clone();
        let previous_password = if let Some(pw) = new_password {
            let prev = self.secrets.get_password(&conn_id).ok();
            self.secrets.set_password(&conn_id, pw)?;
            Some(prev)
        } else {
            None
        };

        *slot = summary;

        if let Err(err) = write_connections_atomic(&self.file_path, &connections) {
            if let Some(prev_opt) = previous_password {
                let rollback_res = match prev_opt {
                    Some(prev) => self.secrets.set_password(&conn_id, &prev),
                    None => self.secrets.delete_password(&conn_id),
                };
                if let Err(rollback_err) = rollback_res {
                    warn!(
                        connection_id = %conn_id,
                        error = %rollback_err,
                        "failed to roll back previous credential after JSON update error"
                    );
                }
            }
            return Err(err);
        }

        debug!(connection_id = %conn_id, "updated connection metadata");
        Ok(())
    }

    /// Removes a connection from `connections.json` and deletes its stored credential.
    ///
    /// # Errors
    /// Returns [`StorageError::NotFound`] if the connection ID does not exist, or [`StorageError`]
    /// on IO/credential failure.
    pub fn delete(&self, id: &str) -> Result<(), StorageError> {
        let mut connections = self.load_all()?;
        let before = connections.len();
        connections.retain(|c| c.id != id);
        if connections.len() == before {
            return Err(StorageError::NotFound);
        }

        write_connections_atomic(&self.file_path, &connections)?;
        self.secrets.delete_password(id)?;
        debug!(connection_id = %id, "deleted connection metadata and credential");
        Ok(())
    }

    /// Removes all saved connections from `connections.json` and deletes all stored credentials.
    ///
    /// # Errors
    /// Returns [`StorageError`] if reading metadata, deleting credentials, or removing the file fails.
    pub fn clear_all(&self) -> Result<(), StorageError> {
        let connections = self.load_all()?;
        for conn in &connections {
            self.secrets.delete_password(&conn.id)?;
        }
        match fs::remove_file(&self.file_path) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(StorageError::Io(err)),
        }
        debug!(
            count = connections.len(),
            "cleared all local connection data"
        );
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
            engine: summary.engine,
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
            engine: db_core::DatabaseEngine::MySql,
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

        let raw_json = fs::read_to_string(&path)?;
        assert!(!raw_json.contains(secret_text));
        assert!(!raw_json.contains("password"));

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
    fn updates_metadata_keeping_existing_password_when_none()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        let path = dir.path().join("connections.json");
        let secrets = Arc::new(InMemorySecretStore::default());
        let store = ConnectionStore::new(path, secrets);

        store.save(sample_summary("conn-1"), &SecretString::from("original_pw"))?;

        let mut updated = sample_summary("conn-1");
        updated.name = "Renamed Docker".to_owned();
        updated.port = 3308;
        store.update(updated, None)?;

        let Some(cfg) = store.load_config("conn-1")? else {
            panic!("expected updated config");
        };
        assert_eq!(cfg.port, 3308);
        assert_eq!(cfg.password.expose_secret(), "original_pw");
        assert_eq!(store.load_all()?[0].name, "Renamed Docker");
        Ok(())
    }

    #[test]
    fn updates_password_in_secret_store_without_leaking_to_json()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        let path = dir.path().join("connections.json");
        let secrets = Arc::new(InMemorySecretStore::default());
        let store = ConnectionStore::new(path.clone(), secrets);

        store.save(sample_summary("conn-1"), &SecretString::from("old_pw"))?;
        let new_pw = SecretString::from("Rotated_New_Pass_99!");
        store.update(sample_summary("conn-1"), Some(&new_pw))?;

        let raw_json = fs::read_to_string(&path)?;
        assert!(!raw_json.contains("Rotated_New_Pass_99!"));

        let Some(cfg) = store.load_config("conn-1")? else {
            panic!("expected updated config");
        };
        assert_eq!(cfg.password.expose_secret(), "Rotated_New_Pass_99!");
        Ok(())
    }

    #[test]
    fn deletes_connection_from_json_and_secret_store() -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        let path = dir.path().join("connections.json");
        let secrets = Arc::new(InMemorySecretStore::default());
        let store = ConnectionStore::new(path, Arc::clone(&secrets) as Arc<dyn SecretStore>);

        store.save(sample_summary("conn-1"), &SecretString::from("pw"))?;
        assert!(secrets.contains("conn-1"));

        store.delete("conn-1")?;
        assert_eq!(store.load_all()?, Vec::<ConnectionSummary>::new());
        assert!(!secrets.contains("conn-1"));
        assert!(matches!(
            store.delete("conn-1"),
            Err(StorageError::NotFound)
        ));
        Ok(())
    }

    #[test]
    fn rolls_back_secret_when_json_write_fails() -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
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
    fn legacy_json_without_engine_defaults_to_mysql() -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        let path = dir.path().join("connections.json");
        fs::write(
            &path,
            r#"{
  "version": 1,
  "connections": [
    {
      "id": "legacy-1",
      "name": "Legacy MySQL",
      "host": "localhost",
      "port": 3306,
      "user": "root",
      "database": "app",
      "useSsl": false
    }
  ]
}"#,
        )?;

        let store = ConnectionStore::new(path, Arc::new(InMemorySecretStore::default()));
        let list = store.load_all()?;
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].engine, db_core::DatabaseEngine::MySql);
        Ok(())
    }

    #[test]
    fn persists_and_reloads_mssql_engine() -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        let path = dir.path().join("connections.json");
        let store = ConnectionStore::new(path, Arc::new(InMemorySecretStore::default()));

        let mut summary = sample_summary("mssql-1");
        summary.engine = db_core::DatabaseEngine::Mssql;
        summary.port = 1434;
        store.save(summary, &SecretString::from("Rsql_Pass123!"))?;

        let list = store.load_all()?;
        assert_eq!(list[0].engine, db_core::DatabaseEngine::Mssql);
        let Some(cfg) = store.load_config("mssql-1")? else {
            panic!("expected saved mssql config");
        };
        assert_eq!(cfg.engine, db_core::DatabaseEngine::Mssql);
        assert_eq!(cfg.port, 1434);
        Ok(())
    }

    #[test]
    fn clears_all_connections_and_removes_file() -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        let path = dir.path().join("connections.json");
        let secrets = Arc::new(InMemorySecretStore::default());
        let store =
            ConnectionStore::new(path.clone(), Arc::clone(&secrets) as Arc<dyn SecretStore>);

        store.save(sample_summary("conn-1"), &SecretString::from("pw-1"))?;
        store.save(sample_summary("conn-2"), &SecretString::from("pw-2"))?;
        assert!(path.exists());
        assert!(secrets.contains("conn-1"));
        assert!(secrets.contains("conn-2"));

        store.clear_all()?;
        assert!(!path.exists());
        assert!(!secrets.contains("conn-1"));
        assert!(!secrets.contains("conn-2"));
        assert_eq!(store.load_all()?, Vec::<ConnectionSummary>::new());
        Ok(())
    }

    #[test]
    fn saves_imported_batch_with_optional_passwords_and_rolls_back_on_error()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempDir::new()?;
        let path = dir.path().join("connections.json");
        let secrets = Arc::new(InMemorySecretStore::default());
        let store =
            ConnectionStore::new(path.clone(), Arc::clone(&secrets) as Arc<dyn SecretStore>);

        let with_pw = sample_summary("imp-with-pw");
        let mut without_pw = sample_summary("imp-no-pw");
        without_pw.name = "No Password Server".to_owned();

        let count = store.save_batch(vec![
            (with_pw, Some(SecretString::from("imported_secret_123"))),
            (without_pw, None),
        ])?;
        assert_eq!(count, 2);
        assert!(secrets.contains("imp-with-pw"));
        assert!(!secrets.contains("imp-no-pw"));

        let raw_json = fs::read_to_string(&path)?;
        assert!(!raw_json.contains("imported_secret_123"));

        assert!(matches!(
            store.load_config("imp-no-pw"),
            Err(StorageError::MissingCredential)
        ));

        let invalid_target = dir.path().join("dir_not_file");
        fs::create_dir(&invalid_target)?;
        let failing_store =
            ConnectionStore::new(invalid_target, Arc::clone(&secrets) as Arc<dyn SecretStore>);
        let res = failing_store.save_batch(vec![(
            sample_summary("imp-rollback"),
            Some(SecretString::from("must_rollback")),
        )]);
        assert!(res.is_err());
        assert!(!secrets.contains("imp-rollback"));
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
