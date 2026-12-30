mod beekeeper;
mod datagrip;
mod dbeaver;
mod heidisql;
mod pgadmin;
mod urls;
mod workbench;

use std::fmt;

use db_core::{AppError, DatabaseEngine};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::state::ConnectionSummary;

/// Maximum accepted import payload size (2 MiB).
pub const MAX_IMPORT_BYTES: usize = 2 * 1024 * 1024;

/// Supported third-party import sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImportSource {
    #[default]
    Auto,
    Dbeaver,
    Datagrip,
    Heidisql,
    Beekeeper,
    Pgadmin,
    Workbench,
    Urls,
}

/// Typed errors for third-party connection import parsing.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ImportError {
    #[error("import input is empty")]
    EmptyInput,

    #[error("import input exceeds the 2 MB size limit")]
    InputTooLarge,

    #[error(
        "Unsupported database engine \"{engine}\". rSQL currently supports MySQL, MariaDB, PostgreSQL, and SQL Server."
    )]
    UnsupportedEngine { engine: String },

    #[error(
        "could not detect a supported format; choose a source tool or paste valid connection URLs"
    )]
    UnrecognizedFormat,

    #[error("invalid {source_name} format: {details}")]
    ParseFailed {
        source_name: &'static str,
        details: String,
    },

    #[error("no connections were found in the provided input")]
    NoConnectionsFound,
}

impl From<&ImportError> for AppError {
    fn from(err: &ImportError) -> Self {
        Self {
            code: None,
            message: err.to_string(),
        }
    }
}

/// Internal parsed candidate kept in Rust memory until commit (may hold an inline `SecretString`).
#[derive(Clone)]
pub struct ParsedCandidate {
    pub temp_id: String,
    pub engine: DatabaseEngine,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub database: Option<String>,
    pub use_ssl: bool,
    pub password: Option<SecretString>,
}

impl fmt::Debug for ParsedCandidate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ParsedCandidate")
            .field("temp_id", &self.temp_id)
            .field("engine", &self.engine)
            .field("name", &self.name)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("database", &self.database)
            .field("use_ssl", &self.use_ssl)
            .field("password", &self.password.as_ref().map(|_| "[REDACTED]"))
            .finish()
    }
}

impl ParsedCandidate {
    /// Converts this internal candidate into a sanitized preview DTO (never exposes password).
    #[must_use]
    pub fn to_preview(&self, existing: &[ConnectionSummary]) -> ImportCandidatePreview {
        let has_password = self
            .password
            .as_ref()
            .is_some_and(|pw| !pw.expose_secret().is_empty());
        let is_duplicate = existing
            .iter()
            .any(|conn| is_duplicate_connection(self, conn));

        ImportCandidatePreview {
            temp_id: self.temp_id.clone(),
            engine: self.engine,
            name: self.name.clone(),
            host: self.host.clone(),
            port: self.port,
            user: self.user.clone(),
            database: self.database.clone(),
            use_ssl: self.use_ssl,
            has_password,
            is_duplicate,
        }
    }

    /// Converts this candidate into a persisted [`ConnectionSummary`] with a fresh UUID and
    /// optional non-empty secret.
    #[must_use]
    pub fn into_persisted(self) -> (ConnectionSummary, Option<SecretString>) {
        let password = self.password.filter(|pw| !pw.expose_secret().is_empty());
        let summary = ConnectionSummary {
            id: Uuid::new_v4().to_string(),
            engine: self.engine,
            name: self.name,
            host: self.host,
            port: self.port,
            user: self.user,
            database: self.database,
            use_ssl: self.use_ssl,
        };
        (summary, password)
    }
}

/// Sanitized candidate returned to the frontend for user review (never includes password).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCandidatePreview {
    pub temp_id: String,
    pub engine: DatabaseEngine,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub database: Option<String>,
    pub use_ssl: bool,
    pub has_password: bool,
    pub is_duplicate: bool,
}

/// Response returned by `preview_import_connections`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreviewResponse {
    pub detected_source: ImportSource,
    pub candidates: Vec<ImportCandidatePreview>,
}

/// Result returned by `commit_import_connections`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportCommitResult {
    pub imported_count: usize,
    pub needing_password_count: usize,
}

/// Validates and maps a raw third-party database type/provider/scheme string into a
/// supported [`DatabaseEngine`].
///
/// Every third-party parser MUST call this **first** before parsing host, port, user,
/// database, or SSL options so unsupported databases fail fast regardless of the source IDE.
///
/// # Errors
/// Returns [`ImportError::UnsupportedEngine`] for any engine other than MySQL/MariaDB,
/// PostgreSQL, or SQL Server.
pub fn resolve_supported_engine(raw: &str) -> Result<DatabaseEngine, ImportError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ImportError::UnsupportedEngine {
            engine: "unknown".to_owned(),
        });
    }

    let normalized = trimmed.to_ascii_lowercase();

    if matches!(normalized.as_str(), "mariadb" | "maria" | "jdbc:mariadb")
        || normalized.contains("mariadb")
    {
        return Ok(DatabaseEngine::MariaDb);
    }

    if matches!(
        normalized.as_str(),
        "mysql" | "mysql8" | "mysql5" | "mysql.8" | "tidb" | "jdbc:mysql"
    ) || normalized.contains("mysql")
    {
        return Ok(DatabaseEngine::MySql);
    }

    if matches!(
        normalized.as_str(),
        "postgres"
            | "postgresql"
            | "pg"
            | "pgsql"
            | "postgres-jdbc"
            | "jdbc:postgresql"
            | "cockroachdb"
            | "redshift"
    ) || normalized.contains("postgres")
        || normalized.contains("pgsql")
    {
        return Ok(DatabaseEngine::Postgres);
    }

    if matches!(
        normalized.as_str(),
        "mssql"
            | "sqlserver"
            | "sql-server"
            | "sql_server"
            | "ms-sql"
            | "azure-sql"
            | "azuresql"
            | "tds"
            | "jtds"
            | "jdbc:sqlserver"
            | "jdbc:jtds:sqlserver"
    ) || normalized.contains("sqlserver")
        || normalized.contains("mssql")
    {
        return Ok(DatabaseEngine::Mssql);
    }

    Err(ImportError::UnsupportedEngine {
        engine: trimmed.to_owned(),
    })
}

/// Returns the default TCP port for `engine`.
#[must_use]
pub const fn default_port_for(engine: DatabaseEngine) -> u16 {
    match engine {
        DatabaseEngine::MySql | DatabaseEngine::MariaDb => 3306,
        DatabaseEngine::Postgres => 5432,
        DatabaseEngine::Mssql => 1433,
    }
}

/// Returns `true` when `candidate` duplicates an existing saved connection by either
/// identical connection tuple `(engine, host, port, user, database)` or identical name
/// (case-insensitive).
#[must_use]
pub fn is_duplicate_connection(candidate: &ParsedCandidate, existing: &ConnectionSummary) -> bool {
    if candidate.name.eq_ignore_ascii_case(&existing.name) {
        return true;
    }

    let same_db = match (&candidate.database, &existing.database) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        (None, None) => true,
        _ => false,
    };

    candidate.engine == existing.engine
        && candidate.host.eq_ignore_ascii_case(&existing.host)
        && candidate.port == existing.port
        && candidate.user.eq_ignore_ascii_case(&existing.user)
        && same_db
}

/// Parses third-party connection settings from `content` using either an explicit
/// `source_hint` or automatic format detection.
///
/// # Errors
/// Returns [`ImportError`] if input is empty, exceeds [`MAX_IMPORT_BYTES`], contains an
/// unsupported database engine (fail-fast), cannot be recognized, or has no connections.
pub fn parse_import_content(
    content: &str,
    source_hint: ImportSource,
) -> Result<(ImportSource, Vec<ParsedCandidate>), ImportError> {
    if content.len() > MAX_IMPORT_BYTES {
        return Err(ImportError::InputTooLarge);
    }

    let trimmed = content.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err(ImportError::EmptyInput);
    }

    let resolved_source = match source_hint {
        ImportSource::Auto => detect_source(trimmed)?,
        explicit => explicit,
    };

    let candidates = match resolved_source {
        ImportSource::Auto => return Err(ImportError::UnrecognizedFormat),
        ImportSource::Dbeaver => dbeaver::parse(trimmed)?,
        ImportSource::Datagrip => datagrip::parse(trimmed)?,
        ImportSource::Heidisql => heidisql::parse(trimmed)?,
        ImportSource::Beekeeper => beekeeper::parse(trimmed)?,
        ImportSource::Pgadmin => pgadmin::parse(trimmed)?,
        ImportSource::Workbench => workbench::parse(trimmed)?,
        ImportSource::Urls => urls::parse(trimmed)?,
    };

    if candidates.is_empty() {
        return Err(ImportError::NoConnectionsFound);
    }

    Ok((resolved_source, candidates))
}

fn detect_source(trimmed: &str) -> Result<ImportSource, ImportError> {
    if (trimmed.starts_with('{') || trimmed.starts_with('['))
        && let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed)
    {
        if value
            .get("connections")
            .and_then(serde_json::Value::as_object)
            .is_some()
        {
            return Ok(ImportSource::Dbeaver);
        }
        if value
            .get("Servers")
            .and_then(serde_json::Value::as_object)
            .is_some()
        {
            return Ok(ImportSource::Pgadmin);
        }
        if value.is_array()
            || value.get("connectionType").is_some()
            || value
                .get("connections")
                .and_then(serde_json::Value::as_array)
                .is_some()
        {
            return Ok(ImportSource::Beekeeper);
        }
    }

    if trimmed.starts_with('<') {
        if trimmed.contains("<data-source") || trimmed.contains("DataSourceManagerImpl") {
            return Ok(ImportSource::Datagrip);
        }
        if trimmed.contains("db.mgmt.Connection") || trimmed.contains("<data grt_format") {
            return Ok(ImportSource::Workbench);
        }
    }

    if trimmed.contains("Servers\\") && (trimmed.contains("<|||>") || trimmed.contains("NetType")) {
        return Ok(ImportSource::Heidisql);
    }

    if urls::looks_like_url_input(trimmed) {
        return Ok(ImportSource::Urls);
    }

    Err(ImportError::UnrecognizedFormat)
}

pub(crate) fn clean_optional(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

pub(crate) fn fallback_name(engine: DatabaseEngine, host: &str, database: Option<&str>) -> String {
    let prefix = match engine {
        DatabaseEngine::MySql => "MySQL",
        DatabaseEngine::MariaDb => "MariaDB",
        DatabaseEngine::Postgres => "PostgreSQL",
        DatabaseEngine::Mssql => "SQL Server",
    };
    match database {
        Some(db) if !db.is_empty() => format!("{prefix} ({host}/{db})"),
        _ => format!("{prefix} ({host})"),
    }
}

pub(crate) fn new_temp_id() -> String {
    Uuid::new_v4().to_string()
}

pub(crate) fn parse_port(raw: Option<&str>, engine: DatabaseEngine) -> u16 {
    raw.and_then(|s| s.trim().parse::<u16>().ok())
        .filter(|&p| p > 0)
        .unwrap_or_else(|| default_port_for(engine))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_supported_engines_and_fails_fast_on_unsupported() {
        assert_eq!(resolve_supported_engine("mysql"), Ok(DatabaseEngine::MySql));
        assert_eq!(
            resolve_supported_engine("MariaDB"),
            Ok(DatabaseEngine::MariaDb)
        );
        assert_eq!(
            resolve_supported_engine("postgresql"),
            Ok(DatabaseEngine::Postgres)
        );
        assert_eq!(
            resolve_supported_engine("sqlserver"),
            Ok(DatabaseEngine::Mssql)
        );
        assert_eq!(
            resolve_supported_engine("jdbc:jtds:sqlserver"),
            Ok(DatabaseEngine::Mssql)
        );

        for unsupported in [
            "sqlite",
            "oracle",
            "mongodb",
            "redis",
            "clickhouse",
            "duckdb",
        ] {
            assert!(matches!(
                resolve_supported_engine(unsupported),
                Err(ImportError::UnsupportedEngine { .. })
            ));
        }
    }

    #[test]
    fn rejects_empty_and_oversized_inputs() {
        assert!(matches!(
            parse_import_content("   \n\t ", ImportSource::Auto),
            Err(ImportError::EmptyInput)
        ));

        let oversized = "a".repeat(MAX_IMPORT_BYTES + 1);
        assert!(matches!(
            parse_import_content(&oversized, ImportSource::Auto),
            Err(ImportError::InputTooLarge)
        ));
    }

    #[test]
    fn preview_json_never_exposes_inline_password() -> Result<(), Box<dyn std::error::Error>> {
        let secret = "UltraSecretUrlPass_987!";
        let input =
            format!("postgres://alice:{secret}@db.example.com:5432/analytics?sslmode=require");
        let (source, candidates) = parse_import_content(&input, ImportSource::Auto)?;
        assert_eq!(source, ImportSource::Urls);
        assert_eq!(candidates.len(), 1);

        let preview = ImportPreviewResponse {
            detected_source: source,
            candidates: candidates.iter().map(|c| c.to_preview(&[])).collect(),
        };
        assert!(preview.candidates[0].has_password);

        let json = serde_json::to_string(&preview)?;
        assert!(!json.contains(secret));
        assert!(!json.contains("\"password\""));
        Ok(())
    }

    #[test]
    fn detects_duplicates_by_name_or_connection_tuple() {
        let existing = vec![ConnectionSummary {
            id: "existing-1".to_owned(),
            engine: DatabaseEngine::Postgres,
            name: "Analytics".to_owned(),
            host: "pg.internal".to_owned(),
            port: 5432,
            user: "analyst".to_owned(),
            database: Some("warehouse".to_owned()),
            use_ssl: true,
        }];

        let same_tuple = ParsedCandidate {
            temp_id: "t1".to_owned(),
            engine: DatabaseEngine::Postgres,
            name: "Different Name".to_owned(),
            host: "PG.INTERNAL".to_owned(),
            port: 5432,
            user: "analyst".to_owned(),
            database: Some("warehouse".to_owned()),
            use_ssl: false,
            password: None,
        };
        assert!(same_tuple.to_preview(&existing).is_duplicate);

        let same_name = ParsedCandidate {
            temp_id: "t2".to_owned(),
            engine: DatabaseEngine::MySql,
            name: "analytics".to_owned(),
            host: "other.internal".to_owned(),
            port: 3306,
            user: "root".to_owned(),
            database: None,
            use_ssl: false,
            password: None,
        };
        assert!(same_name.to_preview(&existing).is_duplicate);

        let distinct = ParsedCandidate {
            temp_id: "t3".to_owned(),
            engine: DatabaseEngine::MySql,
            name: "Staging MySQL".to_owned(),
            host: "mysql.internal".to_owned(),
            port: 3306,
            user: "app".to_owned(),
            database: Some("app".to_owned()),
            use_ssl: true,
            password: None,
        };
        assert!(!distinct.to_preview(&existing).is_duplicate);
    }
}
