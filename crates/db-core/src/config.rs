use std::fmt;
use std::path::PathBuf;

use secrecy::SecretString;
use serde::{Deserialize, Serialize};

use crate::error::DbError;

/// Default MySQL server port.
pub const DEFAULT_PORT: u16 = 3306;

/// Default PostgreSQL server port.
pub const DEFAULT_POSTGRES_PORT: u16 = 5432;

/// Default Microsoft SQL Server port.
pub const DEFAULT_MSSQL_PORT: u16 = 1433;

/// Supported database engines.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DatabaseEngine {
    #[default]
    MySql,
    MariaDb,
    Postgres,
    Mssql,
}

impl DatabaseEngine {
    /// Default TCP port for this engine.
    #[must_use]
    pub const fn default_port(self) -> u16 {
        match self {
            Self::MySql | Self::MariaDb => DEFAULT_PORT,
            Self::Postgres => DEFAULT_POSTGRES_PORT,
            Self::Mssql => DEFAULT_MSSQL_PORT,
        }
    }
}

/// TLS policy for a database connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SslMode {
    /// Plain TCP connection without TLS.
    Disabled,
    /// Requires TLS with certificate and hostname validation; never falls back to plaintext.
    Required,
}

/// Parameters required to open a database session.
#[derive(Clone)]
pub struct ConnectionConfig {
    pub engine: DatabaseEngine,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: SecretString,
    pub database: Option<String>,
    pub ssl: SslMode,
    /// Optional additional root CA certificate (PEM/DER), used for private CAs and tests.
    pub extra_root_cert: Option<PathBuf>,
}

impl ConnectionConfig {
    /// Validates connection parameters at the crate boundary.
    ///
    /// # Errors
    /// Returns [`DbError::InvalidConfig`] when `host` or `user` is blank or `port` is `0`.
    pub fn validate(&self) -> Result<(), DbError> {
        if self.host.trim().is_empty() {
            return Err(DbError::InvalidConfig("host must not be empty"));
        }
        if self.port == 0 {
            return Err(DbError::InvalidConfig("port must be greater than zero"));
        }
        if self.user.trim().is_empty() {
            return Err(DbError::InvalidConfig("user must not be empty"));
        }
        Ok(())
    }
}

impl fmt::Debug for ConnectionConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConnectionConfig")
            .field("engine", &self.engine)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("password", &"[REDACTED]")
            .field("database", &self.database)
            .field("ssl", &self.ssl)
            .field("extra_root_cert", &self.extra_root_cert)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_config() -> ConnectionConfig {
        ConnectionConfig {
            engine: DatabaseEngine::MySql,
            host: "127.0.0.1".to_owned(),
            port: DEFAULT_PORT,
            user: "rsql".to_owned(),
            password: SecretString::from("super-secret-pass"),
            database: Some("rsql_test".to_owned()),
            ssl: SslMode::Disabled,
            extra_root_cert: None,
        }
    }

    #[test]
    fn validate_accepts_valid_config() {
        assert!(valid_config().validate().is_ok());
    }

    #[test]
    fn validate_rejects_empty_host() {
        let mut cfg = valid_config();
        cfg.host = "   ".to_owned();
        assert!(matches!(cfg.validate(), Err(DbError::InvalidConfig(_))));
    }

    #[test]
    fn validate_rejects_zero_port() {
        let mut cfg = valid_config();
        cfg.port = 0;
        assert!(matches!(cfg.validate(), Err(DbError::InvalidConfig(_))));
    }

    #[test]
    fn validate_rejects_empty_user() {
        let mut cfg = valid_config();
        cfg.user = String::new();
        assert!(matches!(cfg.validate(), Err(DbError::InvalidConfig(_))));
    }

    #[test]
    fn debug_format_never_exposes_password() {
        let rendered = format!("{:?}", valid_config());
        assert!(!rendered.contains("super-secret-pass"));
        assert!(rendered.contains("[REDACTED]"));
    }
}
