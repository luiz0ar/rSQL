use serde::Serialize;

/// Maximum number of rows collected per query execution.
pub const MAX_ROWS: usize = 1000;

/// Result of executing a single SQL statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub affected_rows: u64,
    pub elapsed_ms: u64,
    pub truncated: bool,
}
