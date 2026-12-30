use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mysql_async::Conn;
use mysql_async::prelude::Queryable;
use tracing::{debug, info};

use crate::config::ConnectionConfig;
use crate::error::DbError;
use crate::mssql::MssqlCancel;
use crate::postgres::PostgresCancel;
use crate::session::build_opts;

/// Handle that cancels a running query on its associated [`crate::Session`].
///
/// For MySQL, opens a dedicated control connection and runs `KILL QUERY <connection_id>`.
/// For PostgreSQL, sends a protocol cancel request via `tokio_postgres::CancelToken`.
#[derive(Clone)]
pub struct CancelHandle {
    inner: CancelInner,
}

#[derive(Clone)]
enum CancelInner {
    MySql {
        config: Arc<ConnectionConfig>,
        connection_id: u32,
        cancel_requested: Arc<AtomicBool>,
    },
    Postgres(PostgresCancel),
    Mssql(MssqlCancel),
}

impl CancelHandle {
    pub(crate) const fn new_mysql(
        config: Arc<ConnectionConfig>,
        connection_id: u32,
        cancel_requested: Arc<AtomicBool>,
    ) -> Self {
        Self {
            inner: CancelInner::MySql {
                config,
                connection_id,
                cancel_requested,
            },
        }
    }

    pub(crate) const fn new_postgres(payload: PostgresCancel) -> Self {
        Self {
            inner: CancelInner::Postgres(payload),
        }
    }

    pub(crate) const fn new_mssql(payload: MssqlCancel) -> Self {
        Self {
            inner: CancelInner::Mssql(payload),
        }
    }

    /// Returns the MySQL connection ID targeted by this handle, or `0` for other engines.
    #[must_use]
    pub const fn connection_id(&self) -> u32 {
        match &self.inner {
            CancelInner::MySql { connection_id, .. } => *connection_id,
            CancelInner::Postgres(_) | CancelInner::Mssql(_) => 0,
        }
    }

    /// Interrupts the currently running statement on the target session.
    ///
    /// # Errors
    /// Returns [`DbError`] if sending the cancel request fails.
    pub async fn cancel(&self) -> Result<(), DbError> {
        match &self.inner {
            CancelInner::MySql {
                connection_id,
                cancel_requested,
                ..
            } => {
                info!(connection_id = *connection_id, "cancelling MySQL query");
                // Set before sending KILL QUERY so `Session::execute` sees the flag even if
                // MySQL wakes up the target query (e.g. `SELECT SLEEP(30)` returning 1)
                // before the KILL QUERY OK packet arrives here.
                cancel_requested.store(true, Ordering::SeqCst);
                self.send_kill_query().await
            }
            CancelInner::Postgres(pg) => pg.cancel().await,
            CancelInner::Mssql(mssql) => {
                mssql.cancel();
                Ok(())
            }
        }
    }

    /// Sends MySQL `KILL QUERY <connection_id>` without setting the user-cancellation flag.
    ///
    /// Used internally to abort server-side streaming after row truncation.
    pub(crate) async fn send_kill_query(&self) -> Result<(), DbError> {
        let CancelInner::MySql {
            config,
            connection_id,
            ..
        } = &self.inner
        else {
            return Ok(());
        };
        let opts = build_opts(config);
        let mut control = Conn::new(opts).await?;
        // `connection_id` is a `u32`, so formatting is injection-safe (`KILL` does not accept parameters).
        let kill_sql = format!("KILL QUERY {connection_id}");
        let kill_res = control.query_drop(kill_sql).await;
        // Best-effort cleanup of the control connection; preserve the kill result if it failed.
        let _ = control.disconnect().await;
        kill_res?;
        debug!(connection_id = *connection_id, "kill query sent");
        Ok(())
    }
}
