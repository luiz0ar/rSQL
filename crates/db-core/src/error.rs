use serde::Serialize;

/// MySQL error code returned when a running query is interrupted by `KILL QUERY`.
pub(crate) const MYSQL_ERR_QUERY_INTERRUPTED: u16 = 1317;

/// Domain errors returned by `db-core`.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("invalid configuration: {0}")]
    InvalidConfig(&'static str),

    #[error("empty statement")]
    EmptyStatement,

    #[error("only one SQL statement is allowed per execution")]
    MultipleStatements,

    #[error("connection failed: {0}")]
    Connection(String),

    #[error("MySQL error {code}: {message}")]
    Server { code: u16, message: String },

    #[error("PostgreSQL error {sqlstate}: {message}")]
    PostgresServer { sqlstate: String, message: String },

    #[error("SQL Server error {number}: {message}")]
    MssqlServer { number: u32, message: String },

    #[error("query cancelled")]
    Cancelled,
}

/// Serializable error payload matching the frontend/Rust contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppError {
    pub code: Option<u16>,
    pub message: String,
}

impl From<&DbError> for AppError {
    fn from(err: &DbError) -> Self {
        match err {
            DbError::Server { code, message } => Self {
                code: Some(*code),
                message: message.clone(),
            },
            DbError::PostgresServer { sqlstate, message } => Self {
                code: None,
                message: format!("[{sqlstate}] {message}"),
            },
            DbError::MssqlServer { number, message } => Self {
                code: u16::try_from(*number).ok(),
                message: message.clone(),
            },
            DbError::Connection(message) => Self {
                code: None,
                message: message.clone(),
            },
            DbError::InvalidConfig(_)
            | DbError::EmptyStatement
            | DbError::MultipleStatements
            | DbError::Cancelled => Self {
                code: None,
                message: err.to_string(),
            },
        }
    }
}

impl From<mysql_async::Error> for DbError {
    fn from(err: mysql_async::Error) -> Self {
        match err {
            mysql_async::Error::Server(server_err) => {
                if server_err.code == MYSQL_ERR_QUERY_INTERRUPTED {
                    Self::Cancelled
                } else {
                    Self::Server {
                        code: server_err.code,
                        message: server_err.message,
                    }
                }
            }
            mysql_async::Error::Driver(driver_err) => {
                Self::Connection(format_driver_error(driver_err))
            }
            mysql_async::Error::Io(io_err) => Self::Connection(format_io_error(io_err)),
            other => Self::Connection(other.to_string()),
        }
    }
}

fn format_driver_error(err: mysql_async::DriverError) -> String {
    match err {
        mysql_async::DriverError::UnknownAuthPlugin { name } => format!(
            "Unsupported MySQL authentication plugin '{name}'. Use 'caching_sha2_password' or 'mysql_native_password' on the server."
        ),
        mysql_async::DriverError::NoClientSslFlagFromServer => {
            "Server does not support SSL/TLS connections.".to_owned()
        }
        mysql_async::DriverError::ConnectionClosed => {
            "Connection to the MySQL server was closed.".to_owned()
        }
        other => other.to_string(),
    }
}

fn format_io_error(err: mysql_async::IoError) -> String {
    match err {
        mysql_async::IoError::Io(io_err) => format_io_error_en(&io_err),
        mysql_async::IoError::Tls(tls_err) => format!("TLS error: {tls_err}"),
    }
}

/// Formats an OS I/O error in consistent English, avoiding localized Windows
/// `FormatMessageW` strings (e.g. `os error 10061` in pt-BR).
#[must_use]
pub(crate) fn format_io_error_en(err: &std::io::Error) -> String {
    format_io_kind_en(err.kind(), err.raw_os_error())
}

#[must_use]
pub(crate) fn format_io_kind_en(kind: std::io::ErrorKind, raw_os_error: Option<i32>) -> String {
    use std::io::ErrorKind;

    match kind {
        ErrorKind::ConnectionRefused => {
            "Connection refused. Verify that the database server is running and listening on the configured host and port.".to_owned()
        }
        ErrorKind::TimedOut => {
            "Connection timed out. Check the host, port, and firewall rules.".to_owned()
        }
        ErrorKind::ConnectionReset => "Connection was reset by the server.".to_owned(),
        ErrorKind::ConnectionAborted => "Connection was aborted.".to_owned(),
        ErrorKind::UnexpectedEof => "Connection closed unexpectedly by the server.".to_owned(),
        ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable => {
            "Host or network is unreachable.".to_owned()
        }
        ErrorKind::AddrNotAvailable => "Target address is not available.".to_owned(),
        ErrorKind::PermissionDenied => {
            "Permission denied while opening the network connection.".to_owned()
        }
        ErrorKind::NotFound => "Required file or host was not found.".to_owned(),
        _ => match raw_os_error {
            Some(10061) => {
                "Connection refused. Verify that the database server is running and listening on the configured host and port.".to_owned()
            }
            Some(10060) => {
                "Connection timed out. Check the host, port, and firewall rules.".to_owned()
            }
            Some(10054) => "Connection was reset by the server.".to_owned(),
            Some(11001 | 11002 | 11004) => {
                "Could not resolve hostname. Check the host address.".to_owned()
            }
            Some(code) => format!("Network I/O error (OS error {code})."),
            None => format!("Network I/O error ({kind:?})."),
        },
    }
}

impl From<tokio_postgres::Error> for DbError {
    fn from(err: tokio_postgres::Error) -> Self {
        if let Some(db_err) = err.as_db_error() {
            let sqlstate = db_err.code().code();
            if sqlstate == "57014" {
                return Self::Cancelled;
            }
            return Self::PostgresServer {
                sqlstate: sqlstate.to_owned(),
                message: db_err.message().to_owned(),
            };
        }
        let mut source = std::error::Error::source(&err);
        while let Some(inner) = source {
            if let Some(io_err) = inner.downcast_ref::<std::io::Error>() {
                return Self::Connection(format_io_error_en(io_err));
            }
            source = inner.source();
        }
        Self::Connection(err.to_string())
    }
}

impl From<tiberius::error::Error> for DbError {
    fn from(err: tiberius::error::Error) -> Self {
        match err {
            tiberius::error::Error::Server(token_err) => Self::MssqlServer {
                number: token_err.code(),
                message: token_err.message().to_owned(),
            },
            tiberius::error::Error::Io { kind, .. } => {
                Self::Connection(format_io_kind_en(kind, None))
            }
            tiberius::error::Error::Tls(message) => {
                Self::Connection(format!("TLS error: {message}"))
            }
            other => Self::Connection(other.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn maps_mysql_1317_to_cancelled() {
        let mysql_err = mysql_async::Error::Server(mysql_async::ServerError {
            code: MYSQL_ERR_QUERY_INTERRUPTED,
            message: "Query execution was interrupted".to_owned(),
            state: "70100".to_owned(),
        });

        let mapped = DbError::from(mysql_err);
        assert!(matches!(mapped, DbError::Cancelled));
    }

    #[test]
    fn maps_other_server_errors_preserving_code_and_message() {
        let mysql_err = mysql_async::Error::Server(mysql_async::ServerError {
            code: 1064,
            message: "You have an error in your SQL syntax".to_owned(),
            state: "42000".to_owned(),
        });

        let mapped = DbError::from(mysql_err);
        match mapped {
            DbError::Server { code, message } => {
                assert_eq!(code, 1064);
                assert_eq!(message, "You have an error in your SQL syntax");
            }
            other => panic!("expected DbError::Server, got {other:?}"),
        }
    }

    #[test]
    fn maps_unknown_auth_plugin_to_actionable_message() {
        let mysql_err = mysql_async::Error::Driver(mysql_async::DriverError::UnknownAuthPlugin {
            name: "sha256_password".to_owned(),
        });

        let mapped = DbError::from(mysql_err);
        let app_err = AppError::from(&mapped);
        assert_eq!(app_err.code, None);
        assert!(app_err.message.contains("sha256_password"));
        assert!(app_err.message.contains("caching_sha2_password"));
        assert!(!app_err.message.contains("Driver error"));
    }

    #[test]
    fn formats_localized_io_errors_in_english() {
        let mysql_err = mysql_async::Error::Io(mysql_async::IoError::Io(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            "Nenhuma conexão pôde ser feita (os error 10061)",
        )));

        let app_err = AppError::from(&DbError::from(mysql_err));
        assert_eq!(app_err.code, None);
        assert!(app_err.message.starts_with("Connection refused."));
        assert!(!app_err.message.contains("Nenhuma"));

        let dns_msg = format_io_kind_en(io::ErrorKind::Other, Some(11001));
        assert!(dns_msg.contains("Could not resolve hostname"));
    }

    #[test]
    fn converts_db_error_to_app_error() {
        let server = DbError::Server {
            code: 1064,
            message: "syntax error".to_owned(),
        };
        assert_eq!(
            AppError::from(&server),
            AppError {
                code: Some(1064),
                message: "syntax error".to_owned(),
            }
        );

        let cancelled = DbError::Cancelled;
        assert_eq!(
            AppError::from(&cancelled),
            AppError {
                code: None,
                message: "query cancelled".to_owned(),
            }
        );
    }
}
