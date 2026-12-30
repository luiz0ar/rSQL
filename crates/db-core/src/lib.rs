//! Database core for rSQL: connects to MySQL, runs a statement and returns a bounded result.

pub mod cancel;
pub mod config;
pub mod error;
pub mod result;
pub mod session;
mod sql;
mod value;

pub use cancel::CancelHandle;
pub use config::{ConnectionConfig, DEFAULT_PORT, SslMode};
pub use error::{AppError, DbError};
pub use result::{MAX_ROWS, QueryResult};
pub use session::Session;
