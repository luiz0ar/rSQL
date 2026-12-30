use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mysql_async::Conn;
use mysql_async::prelude::Queryable;
use tracing::{debug, info};

use crate::config::ConnectionConfig;
use crate::error::DbError;
use crate::session::build_opts;

/// Handle that cancels a running query on its associated [`crate::Session`].
///
/// Opens a dedicated control connection and runs `KILL QUERY <connection_id>`,
/// so cancellation does not contend with the mutable borrow of `Session::execute`.
#[derive(Clone)]
pub struct CancelHandle {
    config: Arc<ConnectionConfig>,
    connection_id: u32,
    cancel_requested: Arc<AtomicBool>,
}

impl CancelHandle {
    pub(crate) const fn new(
        config: Arc<ConnectionConfig>,
        connection_id: u32,
        cancel_requested: Arc<AtomicBool>,
    ) -> Self {
        Self {
            config,
            connection_id,
            cancel_requested,
        }
    }

    /// Returns the MySQL connection ID targeted by this handle.
    #[must_use]
    pub const fn connection_id(&self) -> u32 {
        self.connection_id
    }

    /// Interrupts the currently running statement on the target session.
    ///
    /// # Errors
    /// Returns [`DbError`] if the control connection or `KILL QUERY` fails.
    pub async fn cancel(&self) -> Result<(), DbError> {
        info!(connection_id = self.connection_id, "cancelling query");
        // Set before sending KILL QUERY so `Session::execute` sees the flag even if
        // MySQL wakes up the target query (e.g. `SELECT SLEEP(30)` returning 1)
        // before the KILL QUERY OK packet arrives here.
        self.cancel_requested.store(true, Ordering::SeqCst);
        self.send_kill_query().await
    }

    /// Sends `KILL QUERY <connection_id>` without setting the user-cancellation flag.
    ///
    /// Used internally to abort server-side streaming after row truncation.
    pub(crate) async fn send_kill_query(&self) -> Result<(), DbError> {
        let opts = build_opts(&self.config);
        let mut control = Conn::new(opts).await?;
        // `connection_id` is a `u32`, so formatting is injection-safe (`KILL` does not accept parameters).
        let kill_sql = format!("KILL QUERY {}", self.connection_id);
        let kill_res = control.query_drop(kill_sql).await;
        // Best-effort cleanup of the control connection; preserve the kill result if it failed.
        let _ = control.disconnect().await;
        kill_res?;
        debug!(connection_id = self.connection_id, "kill query sent");
        Ok(())
    }
}
