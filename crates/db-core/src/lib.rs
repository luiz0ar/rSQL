//! Database core for rSQL: connects to MySQL, PostgreSQL, or SQL Server, runs a statement and returns a bounded result.

pub mod cancel;
pub mod config;
pub mod error;
mod mssql;
mod postgres;
pub mod result;
pub mod schema;
pub mod session;
mod sql;
mod value;

pub use cancel::CancelHandle;
pub use config::{
    ConnectionConfig, DEFAULT_MSSQL_PORT, DEFAULT_PORT, DEFAULT_POSTGRES_PORT, DatabaseEngine,
    SslMode,
};
pub use error::{AppError, DbError};
pub use result::{MAX_ROWS, QueryResult};
pub use schema::{ColumnDetail, IndexDetail, TableDetails, TableSummary};
pub use session::Session;
