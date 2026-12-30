use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime};
use futures_util::TryStreamExt;
use rust_decimal::Decimal;
use secrecy::ExposeSecret;
use tiberius::{AuthMethod, Client, ColumnData, Config, EncryptionLevel, QueryItem, Row};
use tokio::net::TcpStream;
use tokio::sync::Notify;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};
use tracing::{debug, info, warn};

use crate::config::{ConnectionConfig, SslMode};
use crate::error::{DbError, format_io_error_en};
use crate::result::{MAX_ROWS, QueryResult};
use crate::schema::{ColumnDetail, IndexDetail, TableDetails, TableSummary};

/// Active Microsoft SQL Server session backed by `tiberius-ng`.
pub(crate) struct MssqlSession {
    client: Client<Compat<TcpStream>>,
    session_closed: bool,
    cancel_requested: Arc<AtomicBool>,
    cancel_notify: Arc<Notify>,
}

/// Cloneable cancellation payload for a SQL Server session.
#[derive(Clone)]
pub(crate) struct MssqlCancel {
    cancel_requested: Arc<AtomicBool>,
    cancel_notify: Arc<Notify>,
}

impl MssqlCancel {
    pub(crate) fn cancel(&self) {
        info!("cancelling SQL Server query");
        self.cancel_requested.store(true, Ordering::SeqCst);
        self.cancel_notify.notify_one();
    }
}

impl MssqlSession {
    pub(crate) async fn connect(config: &ConnectionConfig) -> Result<Self, DbError> {
        info!(ssl = ?config.ssl, "connecting to SQL Server");
        debug!(host = %config.host, port = config.port, "SQL Server target endpoint");

        let client = open_client(config).await?;
        debug!("connected to SQL Server");

        Ok(Self {
            client,
            session_closed: false,
            cancel_requested: Arc::new(AtomicBool::new(false)),
            cancel_notify: Arc::new(Notify::new()),
        })
    }

    pub(crate) fn cancel_payload(&self) -> MssqlCancel {
        MssqlCancel {
            cancel_requested: Arc::clone(&self.cancel_requested),
            cancel_notify: Arc::clone(&self.cancel_notify),
        }
    }

    pub(crate) async fn execute(&mut self, sql: &str) -> Result<QueryResult, DbError> {
        if self.session_closed {
            return Err(DbError::Connection(
                "SQL Server session was closed after cancellation (any open transaction or temporary tables were lost). Reconnect to continue.".to_owned(),
            ));
        }

        self.cancel_requested.store(false, Ordering::SeqCst);
        let started = Instant::now();

        let (columns, rows, truncated, cancelled) = self.stream_query(sql).await?;

        if cancelled {
            if let Err(err) = self.client.cancel_query().await {
                warn!(error = %err, "failed to send TDS attention packet on cancel");
            }
            // `tiberius-ng` 0.14 leaves a shifted response token after Attention; rather than
            // silently reconnecting (which would hide lost transactions or #temp tables),
            // mark this session closed so the user is explicitly informed and reconnects.
            self.session_closed = true;
            self.cancel_requested.store(false, Ordering::SeqCst);
            return Err(DbError::Cancelled);
        }

        if self.cancel_requested.swap(false, Ordering::SeqCst) {
            return Err(DbError::Cancelled);
        }

        let affected_rows = if columns.is_empty() {
            self.fetch_rowcount().await.unwrap_or(0)
        } else {
            0
        };

        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        info!(
            rows = rows.len(),
            affected_rows, elapsed_ms, truncated, "executed SQL Server statement"
        );

        Ok(QueryResult {
            columns,
            rows,
            affected_rows,
            elapsed_ms,
            truncated,
        })
    }

    async fn stream_query(
        &mut self,
        sql: &str,
    ) -> Result<(Vec<String>, Vec<Vec<Option<String>>>, bool, bool), DbError> {
        let cancel_notify = Arc::clone(&self.cancel_notify);
        let mut columns: Vec<String> = Vec::new();
        let mut rows: Vec<Vec<Option<String>>> = Vec::new();
        let mut truncated = false;

        let stream_fut = async {
            let mut stream = self.client.simple_query(sql).await?;
            while let Some(item) = stream.try_next().await? {
                match item {
                    QueryItem::Metadata(meta) => {
                        if columns.is_empty() {
                            columns = meta.columns().iter().map(|c| c.name().to_owned()).collect();
                        }
                    }
                    QueryItem::Row(row) => {
                        if columns.is_empty() {
                            columns = row.columns().iter().map(|c| c.name().to_owned()).collect();
                        }
                        if rows.len() == MAX_ROWS {
                            // `SET ROWCOUNT 1001` caps SELECT output on the server, so only
                            // 1 extra row arrives here; drain to EOF to keep TDS in sync.
                            truncated = true;
                            continue;
                        }
                        rows.push(convert_row(row));
                    }
                }
            }
            Ok::<(), DbError>(())
        };

        tokio::select! {
            biased;
            () = cancel_notify.notified() => Ok((Vec::new(), Vec::new(), false, true)),
            res = stream_fut => {
                res?;
                Ok((columns, rows, truncated, false))
            }
        }
    }

    async fn fetch_rowcount(&mut self) -> Result<u64, DbError> {
        let row = self
            .client
            .simple_query("SELECT CAST(@@ROWCOUNT AS BIGINT)")
            .await?
            .into_row()
            .await?;
        let count = row
            .and_then(|r| r.try_get::<i64, _>(0).ok().flatten())
            .and_then(|v| u64::try_from(v).ok())
            .unwrap_or(0);
        Ok(count)
    }

    pub(crate) async fn list_databases(&mut self) -> Result<Vec<String>, DbError> {
        let rows = self
            .client
            .simple_query(
                "SELECT CAST(SCHEMA_NAME AS NVARCHAR(256)) \
                 FROM INFORMATION_SCHEMA.SCHEMATA \
                 ORDER BY SCHEMA_NAME",
            )
            .await?
            .into_first_result()
            .await?;

        let schemas: Vec<String> = rows
            .into_iter()
            .filter_map(|r| r.get::<&str, _>(0).map(str::to_owned))
            .collect();
        debug!(count = schemas.len(), "listed SQL Server schemas");
        Ok(schemas)
    }

    pub(crate) async fn list_tables(&mut self, schema: &str) -> Result<Vec<TableSummary>, DbError> {
        let rows = self
            .client
            .query(
                "SELECT CAST(t.TABLE_NAME AS NVARCHAR(256)), \
                        CAST(t.TABLE_TYPE AS NVARCHAR(64)), \
                        CAST(SUM(CASE WHEN p.index_id IN (0, 1) THEN p.rows ELSE 0 END) AS BIGINT) \
                 FROM INFORMATION_SCHEMA.TABLES t \
                 LEFT JOIN sys.schemas s ON s.name = t.TABLE_SCHEMA \
                 LEFT JOIN sys.tables st ON st.schema_id = s.schema_id AND st.name = t.TABLE_NAME \
                 LEFT JOIN sys.partitions p ON p.object_id = st.object_id \
                 WHERE t.TABLE_SCHEMA = @P1 \
                 GROUP BY t.TABLE_NAME, t.TABLE_TYPE \
                 ORDER BY t.TABLE_NAME",
                &[&schema],
            )
            .await?
            .into_first_result()
            .await?;

        let tables = rows
            .into_iter()
            .filter_map(|r| {
                let name = r.get::<&str, _>(0)?.to_owned();
                let table_type = r.get::<&str, _>(1).unwrap_or("BASE TABLE").to_owned();
                let est = r.get::<i64, _>(2).and_then(|v| u64::try_from(v).ok());
                Some(TableSummary {
                    name,
                    table_type,
                    estimated_rows: est,
                })
            })
            .collect::<Vec<_>>();

        debug!(schema = %schema, count = tables.len(), "listed SQL Server tables");
        Ok(tables)
    }

    pub(crate) async fn describe_table(
        &mut self,
        schema: &str,
        table: &str,
    ) -> Result<TableDetails, DbError> {
        let col_rows = self
            .client
            .query(
                "SELECT CAST(c.COLUMN_NAME AS NVARCHAR(256)), \
                        CAST(CASE \
                            WHEN c.CHARACTER_MAXIMUM_LENGTH = -1 THEN c.DATA_TYPE + '(MAX)' \
                            WHEN c.CHARACTER_MAXIMUM_LENGTH IS NOT NULL THEN c.DATA_TYPE + '(' + CAST(c.CHARACTER_MAXIMUM_LENGTH AS NVARCHAR(16)) + ')' \
                            ELSE c.DATA_TYPE \
                        END AS NVARCHAR(128)), \
                        CAST(c.IS_NULLABLE AS NVARCHAR(8)), \
                        CAST(c.COLUMN_DEFAULT AS NVARCHAR(MAX)), \
                        CAST(COALESCE(COLUMNPROPERTY(OBJECT_ID(QUOTENAME(c.TABLE_SCHEMA) + '.' + QUOTENAME(c.TABLE_NAME)), c.COLUMN_NAME, 'IsIdentity'), 0) AS INT) \
                 FROM INFORMATION_SCHEMA.COLUMNS c \
                 WHERE c.TABLE_SCHEMA = @P1 AND c.TABLE_NAME = @P2 \
                 ORDER BY c.ORDINAL_POSITION",
                &[&schema, &table],
            )
            .await?
            .into_first_result()
            .await?;

        if col_rows.is_empty() {
            return Err(DbError::MssqlServer {
                number: 208,
                message: format!("Invalid object name '{schema}.{table}'."),
            });
        }

        let (indexes, col_keys) = self.load_table_indexes(schema, table).await?;

        let columns = col_rows
            .into_iter()
            .filter_map(|r| {
                let name = r.get::<&str, _>(0)?.to_owned();
                let data_type = r.get::<&str, _>(1).unwrap_or_default().to_owned();
                let is_nullable = r.get::<&str, _>(2).unwrap_or("NO");
                let default_value = r.get::<&str, _>(3).map(str::to_owned);
                let is_identity = r.get::<i32, _>(4).unwrap_or(0) == 1;
                let key = col_keys.get(&name).cloned().unwrap_or_default();
                let extra = if is_identity {
                    "identity".to_owned()
                } else {
                    String::new()
                };

                Some(ColumnDetail {
                    name,
                    data_type,
                    nullable: is_nullable.eq_ignore_ascii_case("YES"),
                    key,
                    default_value,
                    extra,
                })
            })
            .collect();

        Ok(TableDetails {
            database: schema.to_owned(),
            table: table.to_owned(),
            columns,
            indexes,
        })
    }

    async fn load_table_indexes(
        &mut self,
        schema: &str,
        table: &str,
    ) -> Result<(Vec<IndexDetail>, HashMap<String, String>), DbError> {
        let idx_rows = self
            .client
            .query(
                "SELECT CAST(i.name AS NVARCHAR(256)), \
                        i.is_unique, \
                        i.is_primary_key, \
                        CAST(col.name AS NVARCHAR(256)) \
                 FROM sys.schemas s \
                 JOIN sys.tables t ON t.schema_id = s.schema_id AND t.name = @P2 \
                 JOIN sys.indexes i ON i.object_id = t.object_id AND i.name IS NOT NULL \
                 JOIN sys.index_columns ic ON ic.object_id = i.object_id AND ic.index_id = i.index_id AND ic.is_included_column = 0 \
                 JOIN sys.columns col ON col.object_id = t.object_id AND col.column_id = ic.column_id \
                 WHERE s.name = @P1 \
                 ORDER BY i.is_primary_key DESC, i.name, ic.key_ordinal",
                &[&schema, &table],
            )
            .await?
            .into_first_result()
            .await?;

        let mut indexes: Vec<IndexDetail> = Vec::new();
        let mut index_is_pk: Vec<bool> = Vec::new();
        let mut pos_by_name: HashMap<String, usize> = HashMap::new();

        for r in idx_rows {
            let Some(name) = r.get::<&str, _>(0).map(str::to_owned) else {
                continue;
            };
            let unique = r.get::<bool, _>(1).unwrap_or(false);
            let is_primary = r.get::<bool, _>(2).unwrap_or(false);
            let Some(col_name) = r.get::<&str, _>(3).map(str::to_owned) else {
                continue;
            };

            if let Some(&idx) = pos_by_name.get(&name) {
                if let Some(entry) = indexes.get_mut(idx) {
                    entry.columns.push(col_name);
                }
            } else {
                pos_by_name.insert(name.clone(), indexes.len());
                index_is_pk.push(is_primary);
                indexes.push(IndexDetail {
                    name,
                    unique,
                    columns: vec![col_name],
                });
            }
        }

        let mut col_keys: HashMap<String, String> = HashMap::new();
        for (idx, is_primary) in indexes.iter().zip(index_is_pk) {
            for col in &idx.columns {
                if is_primary {
                    col_keys.insert(col.clone(), "PRI".to_owned());
                } else if idx.unique && idx.columns.len() == 1 {
                    col_keys
                        .entry(col.clone())
                        .or_insert_with(|| "UNI".to_owned());
                } else {
                    col_keys
                        .entry(col.clone())
                        .or_insert_with(|| "MUL".to_owned());
                }
            }
        }

        Ok((indexes, col_keys))
    }

    pub(crate) async fn preview_table(
        &mut self,
        schema: &str,
        table: &str,
    ) -> Result<QueryResult, DbError> {
        let exists = self
            .client
            .query(
                "SELECT 1 FROM INFORMATION_SCHEMA.TABLES WHERE TABLE_SCHEMA = @P1 AND TABLE_NAME = @P2",
                &[&schema, &table],
            )
            .await?
            .into_row()
            .await?;

        if exists.is_none() {
            return Err(DbError::MssqlServer {
                number: 208,
                message: format!("Invalid object name '{schema}.{table}'."),
            });
        }

        let sql = format!(
            "SELECT TOP {} * FROM {}.{}",
            MAX_ROWS + 1,
            quote_mssql_identifier(schema),
            quote_mssql_identifier(table)
        );
        self.execute(&sql).await
    }
}

/// Safely wraps a SQL Server identifier in brackets, doubling any embedded `]`.
#[must_use]
pub(crate) fn quote_mssql_identifier(identifier: &str) -> String {
    let escaped = identifier.replace(']', "]]");
    format!("[{escaped}]")
}

async fn open_client(config: &ConnectionConfig) -> Result<Client<Compat<TcpStream>>, DbError> {
    let mut tds = Config::new();
    tds.host(&config.host);
    tds.port(config.port);
    tds.authentication(AuthMethod::sql_server(
        &config.user,
        config.password.expose_secret(),
    ));

    if let Some(db) = config.database.as_deref().map(str::trim)
        && !db.is_empty()
    {
        tds.database(db);
    }

    match config.ssl {
        SslMode::Required => {
            tds.encryption(EncryptionLevel::Required);
            if let Some(ca_path) = &config.extra_root_cert {
                tds.trust_cert_ca(ca_path.to_string_lossy());
            }
        }
        SslMode::Disabled => {
            // SQL Server encrypts login packets by default even without full TLS;
            // trust the self-signed server cert when the user explicitly disables SSL.
            tds.encryption(EncryptionLevel::On);
            tds.trust_cert();
        }
    }

    let addr = tds.get_addr();
    let tcp = TcpStream::connect(addr)
        .await
        .map_err(|err| DbError::Connection(format_io_error_en(&err)))?;
    tcp.set_nodelay(true)
        .map_err(|err| DbError::Connection(format_io_error_en(&err)))?;

    let mut client = Client::connect(tds, tcp.compat_write()).await?;
    // Cap SELECT output on the server at MAX_ROWS + 1 (does not affect INSERT/UPDATE/DELETE
    // on SQL Server 2012+), allowing accurate truncation detection without flooding the socket.
    let rowcount_sql = format!("SET ROWCOUNT {}", MAX_ROWS + 1);
    client
        .simple_query(rowcount_sql)
        .await?
        .into_results()
        .await?;
    Ok(client)
}

fn convert_row(row: Row) -> Vec<Option<String>> {
    row.into_iter().map(column_data_to_cell).collect()
}

fn column_data_to_cell(data: ColumnData<'_>) -> Option<String> {
    match data {
        ColumnData::U8(v) => v.map(|n| n.to_string()),
        ColumnData::I16(v) => v.map(|n| n.to_string()),
        ColumnData::I32(v) => v.map(|n| n.to_string()),
        ColumnData::I64(v) => v.map(|n| n.to_string()),
        ColumnData::F32(v) => v.map(|n| n.to_string()),
        ColumnData::F64(v) => v.map(|n| n.to_string()),
        ColumnData::Bit(v) => v.map(|b| if b { "true" } else { "false" }.to_owned()),
        ColumnData::String(v) => v.map(std::borrow::Cow::into_owned),
        ColumnData::Guid(v) => v.map(|g| g.to_string()),
        ColumnData::Binary(v) => v.map(|bytes| format_hex(&bytes)),
        ColumnData::Numeric(v) => v
            .and_then(|n| {
                <Decimal as tiberius::FromSql>::from_sql(&ColumnData::Numeric(Some(n)))
                    .ok()
                    .flatten()
            })
            .map(|d| d.to_string()),
        ColumnData::Xml(v) => v.map(|xml| xml.into_owned().into_string()),
        ColumnData::DateTime(v) => v
            .and_then(|dt| {
                <NaiveDateTime as tiberius::FromSql>::from_sql(&ColumnData::DateTime(Some(dt)))
                    .ok()
                    .flatten()
            })
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S%.f").to_string()),
        ColumnData::SmallDateTime(v) => v
            .and_then(|dt| {
                <NaiveDateTime as tiberius::FromSql>::from_sql(&ColumnData::SmallDateTime(Some(dt)))
                    .ok()
                    .flatten()
            })
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string()),
        ColumnData::DateTime2(v) => v
            .and_then(|dt| {
                <NaiveDateTime as tiberius::FromSql>::from_sql(&ColumnData::DateTime2(Some(dt)))
                    .ok()
                    .flatten()
            })
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S%.f").to_string()),
        ColumnData::Date(v) => v
            .and_then(|d| {
                <NaiveDate as tiberius::FromSql>::from_sql(&ColumnData::Date(Some(d)))
                    .ok()
                    .flatten()
            })
            .map(|d| d.format("%Y-%m-%d").to_string()),
        ColumnData::Time(v) => v
            .and_then(|t| {
                <NaiveTime as tiberius::FromSql>::from_sql(&ColumnData::Time(Some(t)))
                    .ok()
                    .flatten()
            })
            .map(|t| t.format("%H:%M:%S%.f").to_string()),
        ColumnData::DateTimeOffset(v) => v
            .and_then(|dto| {
                <DateTime<FixedOffset> as tiberius::FromSql>::from_sql(&ColumnData::DateTimeOffset(
                    Some(dto),
                ))
                .ok()
                .flatten()
            })
            .map(|dto| dto.to_rfc3339()),
    }
}

fn format_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(2 + bytes.len() * 2);
    out.push_str("0x");
    for byte in bytes {
        let _ = write!(&mut out, "{byte:02X}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_mssql_identifiers_safely() {
        assert_eq!(quote_mssql_identifier("users"), "[users]");
        assert_eq!(quote_mssql_identifier("a]b"), "[a]]b]");
    }

    #[test]
    fn formats_binary_as_uppercase_hex() {
        assert_eq!(format_hex(&[0xDE, 0xAD, 0xBE, 0xEF]), "0xDEADBEEF");
        assert_eq!(format_hex(&[]), "0x");
    }
}
