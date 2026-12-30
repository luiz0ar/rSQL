use mysql_async::prelude::Queryable;
use serde::Serialize;
use tracing::debug;

use crate::error::DbError;
use crate::result::QueryResult;
use crate::session::Session;

/// Summary of a table or view inside a database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableSummary {
    pub name: String,
    pub table_type: String,
    pub estimated_rows: Option<u64>,
}

/// Column definition retrieved from `information_schema.COLUMNS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnDetail {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub key: String,
    pub default_value: Option<String>,
    pub extra: String,
}

/// Index definition retrieved from `information_schema.STATISTICS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexDetail {
    pub name: String,
    pub unique: bool,
    pub columns: Vec<String>,
}

/// Full structural details for a single table or view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableDetails {
    pub database: String,
    pub table: String,
    pub columns: Vec<ColumnDetail>,
    pub indexes: Vec<IndexDetail>,
}

/// Safely wraps a MySQL identifier in backticks, doubling any embedded backticks.
#[must_use]
pub(crate) fn quote_identifier(identifier: &str) -> String {
    let escaped = identifier.replace('`', "``");
    format!("`{escaped}`")
}

impl Session {
    /// Lists all databases visible to the connected user.
    ///
    /// # Errors
    /// Returns [`DbError`] if the metadata query fails.
    pub async fn list_databases(&mut self) -> Result<Vec<String>, DbError> {
        let databases: Vec<String> = self
            .conn_mut()
            .exec_map(
                "SELECT CAST(SCHEMA_NAME AS CHAR) FROM information_schema.SCHEMATA ORDER BY SCHEMA_NAME",
                (),
                |name: String| name,
            )
            .await?;
        debug!(count = databases.len(), "listed databases");
        Ok(databases)
    }

    /// Lists all tables and views in `database` using a parameterized query.
    ///
    /// # Errors
    /// Returns [`DbError::InvalidConfig`] when `database` is empty, or [`DbError`] on query failure.
    pub async fn list_tables(&mut self, database: &str) -> Result<Vec<TableSummary>, DbError> {
        if database.trim().is_empty() {
            return Err(DbError::InvalidConfig("database name must not be empty"));
        }

        let tables: Vec<TableSummary> = self
            .conn_mut()
            .exec_map(
                "SELECT CAST(TABLE_NAME AS CHAR), CAST(TABLE_TYPE AS CHAR), TABLE_ROWS \
                 FROM information_schema.TABLES \
                 WHERE TABLE_SCHEMA = ? \
                 ORDER BY TABLE_NAME",
                (database,),
                |(name, table_type, estimated_rows): (String, String, Option<u64>)| TableSummary {
                    name,
                    table_type,
                    estimated_rows,
                },
            )
            .await?;

        debug!(database = %database, count = tables.len(), "listed tables");
        Ok(tables)
    }

    /// Retrieves column and index metadata for `database.table` using parameterized queries.
    ///
    /// # Errors
    /// Returns [`DbError::InvalidConfig`] when `database` or `table` is empty, or [`DbError`]
    /// if the table does not exist or the query fails.
    pub async fn describe_table(
        &mut self,
        database: &str,
        table: &str,
    ) -> Result<TableDetails, DbError> {
        if database.trim().is_empty() || table.trim().is_empty() {
            return Err(DbError::InvalidConfig(
                "database and table names must not be empty",
            ));
        }

        let columns: Vec<ColumnDetail> = self
            .conn_mut()
            .exec_map(
                "SELECT CAST(COLUMN_NAME AS CHAR), CAST(COLUMN_TYPE AS CHAR), \
                        CAST(IS_NULLABLE AS CHAR), CAST(COLUMN_KEY AS CHAR), \
                        CAST(COLUMN_DEFAULT AS CHAR), CAST(EXTRA AS CHAR) \
                 FROM information_schema.COLUMNS \
                 WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? \
                 ORDER BY ORDINAL_POSITION",
                (database, table),
                |(name, data_type, is_nullable, key, default_value, extra): (
                    String,
                    String,
                    String,
                    String,
                    Option<String>,
                    String,
                )| {
                    ColumnDetail {
                        name,
                        data_type,
                        nullable: is_nullable.eq_ignore_ascii_case("YES"),
                        key,
                        default_value,
                        extra,
                    }
                },
            )
            .await?;

        if columns.is_empty() {
            return Err(DbError::Server {
                code: 1146,
                message: format!("Table '{database}.{table}' doesn't exist"),
            });
        }

        let index_rows: Vec<(String, i64, String)> = self
            .conn_mut()
            .exec_map(
                "SELECT CAST(INDEX_NAME AS CHAR), NON_UNIQUE, \
                        CAST(GROUP_CONCAT(COLUMN_NAME ORDER BY SEQ_IN_INDEX SEPARATOR ',') AS CHAR) \
                 FROM information_schema.STATISTICS \
                 WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? \
                 GROUP BY INDEX_NAME, NON_UNIQUE \
                 ORDER BY (INDEX_NAME = 'PRIMARY') DESC, INDEX_NAME",
                (database, table),
                |row: (String, i64, String)| row,
            )
            .await?;

        let indexes = index_rows
            .into_iter()
            .map(|(name, non_unique, cols)| IndexDetail {
                name,
                unique: non_unique == 0,
                columns: cols.split(',').map(str::to_owned).collect(),
            })
            .collect();

        Ok(TableDetails {
            database: database.to_owned(),
            table: table.to_owned(),
            columns,
            indexes,
        })
    }

    /// Previews up to [`crate::MAX_ROWS`] rows of `database.table`.
    ///
    /// Verifies the table exists via a parameterized `information_schema` lookup before
    /// quoting identifiers and delegating to [`Session::execute`].
    ///
    /// # Errors
    /// Returns [`DbError`] if the table does not exist or execution fails.
    pub async fn preview_table(
        &mut self,
        database: &str,
        table: &str,
    ) -> Result<QueryResult, DbError> {
        if database.trim().is_empty() || table.trim().is_empty() {
            return Err(DbError::InvalidConfig(
                "database and table names must not be empty",
            ));
        }

        let exists: Option<u8> = self
            .conn_mut()
            .exec_first(
                "SELECT 1 FROM information_schema.TABLES WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ?",
                (database, table),
            )
            .await?;

        if exists.is_none() {
            return Err(DbError::Server {
                code: 1146,
                message: format!("Table '{database}.{table}' doesn't exist"),
            });
        }

        let sql = format!(
            "SELECT * FROM {}.{}",
            quote_identifier(database),
            quote_identifier(table)
        );
        self.execute(&sql).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_identifiers_safely() {
        assert_eq!(quote_identifier("users"), "`users`");
        assert_eq!(quote_identifier("a`b"), "`a``b`");
    }
}
