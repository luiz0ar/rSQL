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
            DbError::InvalidConfig(_)
            | DbError::EmptyStatement
            | DbError::MultipleStatements
            | DbError::Connection(_)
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
            other => Self::Connection(other.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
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
