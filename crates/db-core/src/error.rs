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
        mysql_async::IoError::Io(io_err) => io_err.to_string(),
        mysql_async::IoError::Tls(tls_err) => format!("TLS error: {tls_err}"),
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
            tiberius::error::Error::Io { message, .. } => Self::Connection(message),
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
    fn strips_nested_io_error_prefixes() {
        let mysql_err = mysql_async::Error::Io(mysql_async::IoError::Io(io::Error::new(
            io::ErrorKind::ConnectionRefused,
            "connection refused",
        )));

        let app_err = AppError::from(&DbError::from(mysql_err));
        assert_eq!(app_err.code, None);
        assert_eq!(app_err.message, "connection refused");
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
