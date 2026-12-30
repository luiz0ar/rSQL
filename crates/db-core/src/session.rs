use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use mysql_async::prelude::Queryable;
use mysql_async::{Conn, Opts, OptsBuilder, SslOpts};
use secrecy::ExposeSecret;
use tracing::{debug, info, warn};

use crate::cancel::CancelHandle;
use crate::config::{ConnectionConfig, DatabaseEngine, SslMode};
use crate::error::{DbError, MYSQL_ERR_QUERY_INTERRUPTED};
use crate::mssql::MssqlSession;
use crate::postgres::PostgresSession;
use crate::result::{MAX_ROWS, QueryResult};
use crate::sql::validate_single_statement;
use crate::value::{is_binary_column, to_cell};

/// Active single-writer database session reused across executions.
pub struct Session {
    pub(crate) inner: SessionInner,
}

pub(crate) enum SessionInner {
    MySql {
        conn: Conn,
        config: Arc<ConnectionConfig>,
        cancel_requested: Arc<AtomicBool>,
    },
    Postgres(Box<PostgresSession>),
    Mssql(Box<MssqlSession>),
}

impl Session {
    /// Validates `config` and opens a database connection for the configured engine.
    ///
    /// # Errors
    /// Returns [`DbError::InvalidConfig`] on invalid parameters or [`DbError::Connection`] /
    /// [`DbError::Server`] / [`DbError::PostgresServer`] if connecting fails.
    pub async fn connect(config: ConnectionConfig) -> Result<Self, DbError> {
        config.validate()?;
        match config.engine {
            DatabaseEngine::MySql | DatabaseEngine::MariaDb => Self::connect_mysql(config).await,
            DatabaseEngine::Postgres => {
                let pg = PostgresSession::connect(&config).await?;
                Ok(Self {
                    inner: SessionInner::Postgres(Box::new(pg)),
                })
            }
            DatabaseEngine::Mssql => {
                let mssql = MssqlSession::connect(&config).await?;
                Ok(Self {
                    inner: SessionInner::Mssql(Box::new(mssql)),
                })
            }
        }
    }

    async fn connect_mysql(config: ConnectionConfig) -> Result<Self, DbError> {
        info!(ssl = ?config.ssl, "connecting to MySQL");
        debug!(host = %config.host, port = config.port, "MySQL target endpoint");

        let opts = build_opts(&config);
        let mut conn = Conn::new(opts).await?;
        // Cap unbounded SELECT output on the server at MAX_ROWS + 1 so huge tables
        // do not flood the socket; the +1 row lets us detect truncation accurately.
        // Explicit LIMIT clauses still override this, where KILL QUERY acts as fallback.
        let select_limit_sql = format!("SET SESSION sql_select_limit = {}", MAX_ROWS + 1);
        conn.query_drop(select_limit_sql).await?;
        debug!(connection_id = conn.id(), "connected to MySQL");

        Ok(Self {
            inner: SessionInner::MySql {
                conn,
                config: Arc::new(config),
                cancel_requested: Arc::new(AtomicBool::new(false)),
            },
        })
    }

    /// Returns a cloneable [`CancelHandle`] that can interrupt queries on this session.
    #[must_use]
    pub fn cancel_handle(&self) -> CancelHandle {
        match &self.inner {
            SessionInner::MySql {
                conn,
                config,
                cancel_requested,
            } => {
                CancelHandle::new_mysql(Arc::clone(config), conn.id(), Arc::clone(cancel_requested))
            }
            SessionInner::Postgres(pg) => CancelHandle::new_postgres(pg.cancel_payload()),
            SessionInner::Mssql(mssql) => CancelHandle::new_mssql(mssql.cancel_payload()),
        }
    }

    /// Executes a single SQL statement and collects up to [`MAX_ROWS`] rows.
    ///
    /// # Errors
    /// - [`DbError::EmptyStatement`] or [`DbError::MultipleStatements`] on invalid input.
    /// - [`DbError::Cancelled`] when interrupted via [`CancelHandle::cancel`].
    /// - [`DbError::Server`], [`DbError::PostgresServer`] or [`DbError::Connection`] on failure.
    pub async fn execute(&mut self, sql: &str) -> Result<QueryResult, DbError> {
        validate_single_statement(sql)?;
        match &mut self.inner {
            SessionInner::MySql {
                conn,
                config,
                cancel_requested,
            } => execute_mysql(conn, config, cancel_requested, sql).await,
            SessionInner::Postgres(pg) => pg.execute(sql).await,
            SessionInner::Mssql(mssql) => mssql.execute(sql).await,
        }
    }
}

async fn execute_mysql(
    conn: &mut Conn,
    config: &Arc<ConnectionConfig>,
    cancel_requested: &Arc<AtomicBool>,
    sql: &str,
) -> Result<QueryResult, DbError> {
    cancel_requested.store(false, Ordering::SeqCst);

    let started = Instant::now();
    let conn_id = conn.id();
    let mut raw = conn.query_iter(sql).await?;

    let (columns, binary_flags) = extract_column_metadata(&raw);
    let mut rows = Vec::new();
    let mut truncated = false;

    if !columns.is_empty() {
        while let Some(row) = raw.next().await? {
            if rows.len() == MAX_ROWS {
                truncated = true;
                break;
            }
            rows.push(convert_row(&row, &binary_flags));
        }
    }

    let affected_rows = raw.affected_rows();
    if truncated {
        let killer =
            CancelHandle::new_mysql(Arc::clone(config), conn_id, Arc::clone(cancel_requested));
        drain_truncated(raw, &killer, cancel_requested).await?;
    } else {
        raw.drop_result().await?;
    }

    // MySQL's `SELECT SLEEP(n)` catches KILL QUERY and returns `1` instead of error 1317;
    // honor the cancellation flag so callers always receive `DbError::Cancelled`.
    if cancel_requested.swap(false, Ordering::SeqCst) {
        return Err(DbError::Cancelled);
    }

    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    info!(
        rows = rows.len(),
        affected_rows, elapsed_ms, truncated, "executed statement"
    );

    Ok(QueryResult {
        columns,
        rows,
        affected_rows,
        elapsed_ms,
        truncated,
    })
}

pub(crate) fn build_opts(config: &ConnectionConfig) -> Opts {
    let mut builder = OptsBuilder::default()
        .ip_or_hostname(config.host.clone())
        .tcp_port(config.port)
        .user(Some(config.user.clone()))
        .pass(Some(config.password.expose_secret().to_owned()));

    if let Some(db) = &config.database {
        builder = builder.db_name(Some(db.clone()));
    }

    match config.ssl {
        SslMode::Disabled => {
            builder = builder.ssl_opts(None);
        }
        SslMode::Required => {
            let mut ssl_opts = SslOpts::default();
            if let Some(ca_path) = &config.extra_root_cert {
                ssl_opts = ssl_opts.with_root_certs(vec![ca_path.clone().into()]);
            }
            builder = builder.ssl_opts(ssl_opts);
        }
    }

    Opts::from(builder)
}

fn extract_column_metadata(
    raw: &mysql_async::QueryResult<'_, '_, mysql_async::TextProtocol>,
) -> (Vec<String>, Vec<bool>) {
    let cols = raw.columns_ref();
    let names = cols.iter().map(|c| c.name_str().into_owned()).collect();
    let binary_flags = cols.iter().map(is_binary_column).collect();
    (names, binary_flags)
}

fn convert_row(row: &mysql_async::Row, binary_flags: &[bool]) -> Vec<Option<String>> {
    binary_flags
        .iter()
        .enumerate()
        .map(|(idx, &is_bin)| row.as_ref(idx).and_then(|val| to_cell(val, is_bin)))
        .collect()
}

/// Fires `KILL QUERY` concurrently with draining so huge result sets (e.g. explicit
/// `LIMIT 5000000` bypassing `sql_select_limit`) stop streaming without deadlocking.
async fn drain_truncated(
    raw: mysql_async::QueryResult<'_, '_, mysql_async::TextProtocol>,
    killer: &CancelHandle,
    cancel_requested: &AtomicBool,
) -> Result<(), DbError> {
    let (kill_res, drain_res) = tokio::join!(killer.send_kill_query(), raw.drop_result());
    if let Err(err) = kill_res {
        warn!(error = %err, "failed to send KILL QUERY after truncation");
    }
    match drain_res {
        Ok(()) => Ok(()),
        Err(mysql_async::Error::Server(server_err))
            if server_err.code == MYSQL_ERR_QUERY_INTERRUPTED
                && !cancel_requested.load(Ordering::SeqCst) =>
        {
            Ok(())
        }
        Err(err) => Err(DbError::from(err)),
    }
}
