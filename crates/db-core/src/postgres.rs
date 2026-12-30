use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use futures_util::{TryStreamExt, pin_mut};
use native_tls::{Certificate, TlsConnector};
use postgres_native_tls::MakeTlsConnector;
use secrecy::ExposeSecret;
use tokio_postgres::config::SslMode as PgSslMode;
use tokio_postgres::{CancelToken, Client, Config, NoTls, SimpleQueryMessage};
use tracing::{debug, info, warn};

use crate::config::{ConnectionConfig, SslMode};
use crate::error::DbError;
use crate::result::{MAX_ROWS, QueryResult};
use crate::schema::{ColumnDetail, IndexDetail, TableDetails, TableSummary};

/// Active PostgreSQL session backed by `tokio-postgres`.
pub(crate) struct PostgresSession {
    client: Client,
    cancel_token: CancelToken,
    tls_connector: Option<MakeTlsConnector>,
    cancel_requested: Arc<AtomicBool>,
    conn_task: tokio::task::JoinHandle<()>,
}

impl Drop for PostgresSession {
    fn drop(&mut self) {
        self.conn_task.abort();
    }
}

/// Cloneable cancellation payload for a PostgreSQL session.
#[derive(Clone)]
pub(crate) struct PostgresCancel {
    cancel_token: CancelToken,
    tls_connector: Option<MakeTlsConnector>,
    cancel_requested: Arc<AtomicBool>,
}

impl PostgresCancel {
    pub(crate) async fn cancel(&self) -> Result<(), DbError> {
        info!("cancelling PostgreSQL query");
        self.cancel_requested.store(true, Ordering::SeqCst);
        self.send_cancel().await
    }

    async fn send_cancel(&self) -> Result<(), DbError> {
        match &self.tls_connector {
            Some(tls) => self.cancel_token.cancel_query(tls.clone()).await?,
            None => self.cancel_token.cancel_query(NoTls).await?,
        }
        debug!("PostgreSQL cancel request sent");
        Ok(())
    }
}

impl PostgresSession {
    pub(crate) async fn connect(config: &ConnectionConfig) -> Result<Self, DbError> {
        info!(ssl = ?config.ssl, "connecting to PostgreSQL");
        debug!(host = %config.host, port = config.port, "PostgreSQL target endpoint");

        let mut pg = Config::new();
        pg.host(&config.host)
            .port(config.port)
            .user(&config.user)
            .password(config.password.expose_secret());

        if let Some(db) = config.database.as_deref().map(str::trim)
            && !db.is_empty()
        {
            pg.dbname(db);
        }

        let (client, tls_connector, conn_task) = match config.ssl {
            SslMode::Disabled => {
                pg.ssl_mode(PgSslMode::Disable);
                let (client, connection) = pg.connect(NoTls).await?;
                let task = tokio::spawn(async move {
                    if let Err(err) = connection.await {
                        debug!(error = %err, "PostgreSQL connection ended");
                    }
                });
                (client, None, task)
            }
            SslMode::Required => {
                pg.ssl_mode(PgSslMode::Require);
                let tls = build_tls_connector(config)?;
                let (client, connection) = pg.connect(tls.clone()).await?;
                let task = tokio::spawn(async move {
                    if let Err(err) = connection.await {
                        debug!(error = %err, "PostgreSQL TLS connection ended");
                    }
                });
                (client, Some(tls), task)
            }
        };

        let cancel_token = client.cancel_token();
        debug!("connected to PostgreSQL");

        Ok(Self {
            client,
            cancel_token,
            tls_connector,
            cancel_requested: Arc::new(AtomicBool::new(false)),
            conn_task,
        })
    }

    pub(crate) fn cancel_payload(&self) -> PostgresCancel {
        PostgresCancel {
            cancel_token: self.cancel_token.clone(),
            tls_connector: self.tls_connector.clone(),
            cancel_requested: Arc::clone(&self.cancel_requested),
        }
    }

    pub(crate) async fn execute(&mut self, sql: &str) -> Result<QueryResult, DbError> {
        self.cancel_requested.store(false, Ordering::SeqCst);

        let started = Instant::now();
        let stream = self.client.simple_query_raw(sql).await?;
        pin_mut!(stream);

        let mut columns: Vec<String> = Vec::new();
        let mut rows: Vec<Vec<Option<String>>> = Vec::new();
        let mut affected_rows: u64 = 0;
        let mut truncated = false;

        while let Some(msg) = stream.try_next().await? {
            match msg {
                SimpleQueryMessage::RowDescription(desc) => {
                    columns = desc.iter().map(|c| c.name().to_owned()).collect();
                }
                SimpleQueryMessage::Row(row) => {
                    if columns.is_empty() {
                        columns = row.columns().iter().map(|c| c.name().to_owned()).collect();
                    }
                    if rows.len() == MAX_ROWS {
                        truncated = true;
                        break;
                    }
                    let cells = (0..row.len())
                        .map(|idx| row.get(idx).map(format_pg_cell))
                        .collect();
                    rows.push(cells);
                }
                SimpleQueryMessage::CommandComplete(n) => {
                    affected_rows = n;
                }
                _ => {}
            }
        }

        if truncated {
            // First drain a small window of already-in-flight messages so queries that are
            // already finishing (e.g. `LIMIT 1001` in `preview_table` or ~1500-row tables)
            // complete cleanly without sending an out-of-band `CancelRequest` that could
            // arrive late and cancel the next query on this session.
            const FAST_DRAIN_LIMIT: usize = 512;
            let mut finished = false;
            for _ in 0..FAST_DRAIN_LIMIT {
                if !matches!(stream.try_next().await, Ok(Some(_))) {
                    finished = true;
                    break;
                }
            }

            if !finished {
                let cancel = self.cancel_payload();
                if let Err(err) = cancel.send_cancel().await {
                    warn!(error = %err, "failed to cancel truncated PostgreSQL stream");
                }
                // Drain remaining buffered messages from the stream until ReadyForQuery/cancel error.
                while let Ok(Some(_)) = stream.try_next().await {}
            }
        }

        if self.cancel_requested.swap(false, Ordering::SeqCst) {
            return Err(DbError::Cancelled);
        }

        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        info!(
            rows = rows.len(),
            affected_rows, elapsed_ms, truncated, "executed PostgreSQL statement"
        );

        Ok(QueryResult {
            columns,
            rows,
            affected_rows,
            elapsed_ms,
            truncated,
        })
    }

    pub(crate) async fn list_databases(&mut self) -> Result<Vec<String>, DbError> {
        let rows = self
            .client
            .query(
                "SELECT schema_name FROM information_schema.schemata ORDER BY schema_name",
                &[],
            )
            .await?;
        let schemas: Vec<String> = rows.into_iter().map(|r| r.get::<_, String>(0)).collect();
        debug!(count = schemas.len(), "listed PostgreSQL schemas");
        Ok(schemas)
    }

    pub(crate) async fn list_tables(&mut self, schema: &str) -> Result<Vec<TableSummary>, DbError> {
        let rows = self
            .client
            .query(
                "SELECT t.table_name, t.table_type, \
                        CASE WHEN c.reltuples >= 0 THEN c.reltuples::bigint ELSE NULL END \
                 FROM information_schema.tables t \
                 LEFT JOIN pg_namespace n ON n.nspname = t.table_schema \
                 LEFT JOIN pg_class c ON c.relnamespace = n.oid AND c.relname = t.table_name \
                 WHERE t.table_schema = $1 \
                 ORDER BY t.table_name",
                &[&schema],
            )
            .await?;

        let tables = rows
            .into_iter()
            .map(|r| {
                let est: Option<i64> = r.get(2);
                TableSummary {
                    name: r.get(0),
                    table_type: r.get(1),
                    estimated_rows: est.and_then(|v| u64::try_from(v).ok()),
                }
            })
            .collect::<Vec<_>>();

        debug!(schema = %schema, count = tables.len(), "listed PostgreSQL tables");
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
                "SELECT column_name, \
                        CASE \
                            WHEN character_maximum_length IS NOT NULL \
                                THEN data_type || '(' || character_maximum_length || ')' \
                            ELSE data_type \
                        END AS formatted_type, \
                        is_nullable, \
                        column_default, \
                        COALESCE(is_identity, 'NO') AS is_identity \
                 FROM information_schema.columns \
                 WHERE table_schema = $1 AND table_name = $2 \
                 ORDER BY ordinal_position",
                &[&schema, &table],
            )
            .await?;

        if col_rows.is_empty() {
            return Err(DbError::PostgresServer {
                sqlstate: "42P01".to_owned(),
                message: format!("relation \"{schema}.{table}\" does not exist"),
            });
        }

        let (indexes, col_keys) = self.load_table_indexes(schema, table).await?;

        let columns = col_rows
            .into_iter()
            .map(|r| {
                let name: String = r.get(0);
                let data_type: String = r.get(1);
                let is_nullable: String = r.get(2);
                let default_value: Option<String> = r.get(3);
                let is_identity: String = r.get(4);
                let key = col_keys.get(&name).cloned().unwrap_or_default();
                let extra = if is_identity.eq_ignore_ascii_case("YES") {
                    "identity".to_owned()
                } else {
                    String::new()
                };

                ColumnDetail {
                    name,
                    data_type,
                    nullable: is_nullable.eq_ignore_ascii_case("YES"),
                    key,
                    default_value,
                    extra,
                }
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
        &self,
        schema: &str,
        table: &str,
    ) -> Result<(Vec<IndexDetail>, HashMap<String, String>), DbError> {
        let idx_rows = self
            .client
            .query(
                "SELECT i.relname AS index_name, \
                        ix.indisunique AS is_unique, \
                        ix.indisprimary AS is_primary, \
                        array_agg(a.attname::text ORDER BY u.ord) AS cols \
                 FROM pg_namespace n \
                 JOIN pg_class t ON t.relnamespace = n.oid AND t.relname = $2 \
                 JOIN pg_index ix ON ix.indrelid = t.oid \
                 JOIN pg_class i ON i.oid = ix.indexrelid \
                 JOIN LATERAL unnest(ix.indkey) WITH ORDINALITY AS u(attnum, ord) ON true \
                 JOIN pg_attribute a ON a.attrelid = t.oid AND a.attnum = u.attnum \
                 WHERE n.nspname = $1 \
                 GROUP BY i.relname, ix.indisunique, ix.indisprimary \
                 ORDER BY ix.indisprimary DESC, i.relname",
                &[&schema, &table],
            )
            .await?;

        let mut col_keys: HashMap<String, String> = HashMap::new();
        let mut indexes = Vec::with_capacity(idx_rows.len());

        for r in idx_rows {
            let name: String = r.get(0);
            let unique: bool = r.get(1);
            let is_primary: bool = r.get(2);
            let cols: Vec<String> = r.get(3);

            for col in &cols {
                if is_primary {
                    col_keys.insert(col.clone(), "PRI".to_owned());
                } else if unique && cols.len() == 1 {
                    col_keys
                        .entry(col.clone())
                        .or_insert_with(|| "UNI".to_owned());
                } else {
                    col_keys
                        .entry(col.clone())
                        .or_insert_with(|| "MUL".to_owned());
                }
            }

            indexes.push(IndexDetail {
                name,
                unique,
                columns: cols,
            });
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
            .query_opt(
                "SELECT 1 FROM information_schema.tables WHERE table_schema = $1 AND table_name = $2",
                &[&schema, &table],
            )
            .await?;

        if exists.is_none() {
            return Err(DbError::PostgresServer {
                sqlstate: "42P01".to_owned(),
                message: format!("relation \"{schema}.{table}\" does not exist"),
            });
        }

        let sql = format!(
            "SELECT * FROM {}.{} LIMIT {}",
            quote_pg_identifier(schema),
            quote_pg_identifier(table),
            MAX_ROWS + 1
        );
        self.execute(&sql).await
    }
}

fn build_tls_connector(config: &ConnectionConfig) -> Result<MakeTlsConnector, DbError> {
    let mut builder = TlsConnector::builder();
    if let Some(ca_path) = &config.extra_root_cert {
        let bytes = std::fs::read(ca_path)
            .map_err(|err| DbError::Connection(format!("failed to read CA certificate: {err}")))?;
        let cert = Certificate::from_pem(&bytes)
            .map_err(|err| DbError::Connection(format!("invalid PEM certificate: {err}")))?;
        builder.add_root_certificate(cert);
    }
    let connector = builder
        .build()
        .map_err(|err| DbError::Connection(format!("TLS initialization failed: {err}")))?;
    Ok(MakeTlsConnector::new(connector))
}

/// Safely wraps a PostgreSQL identifier in double quotes, doubling any embedded double quotes.
#[must_use]
pub(crate) fn quote_pg_identifier(identifier: &str) -> String {
    let escaped = identifier.replace('"', "\"\"");
    format!("\"{escaped}\"")
}

/// Formats a PostgreSQL simple-query text cell.
///
/// PostgreSQL renders `BYTEA` values in hex format as `\x<hex>`. Normalize those to
/// uppercase `0x<HEX>` to match rSQL's binary cell display convention.
#[must_use]
fn format_pg_cell(raw: &str) -> String {
    if let Some(hex) = raw.strip_prefix("\\x")
        && !hex.is_empty()
        && hex.len().is_multiple_of(2)
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return format!("0x{}", hex.to_ascii_uppercase());
    }
    raw.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_pg_identifiers_safely() {
        assert_eq!(quote_pg_identifier("users"), "\"users\"");
        assert_eq!(quote_pg_identifier("a\"b"), "\"a\"\"b\"");
    }

    #[test]
    fn formats_pg_bytea_hex_to_uppercase_0x() {
        assert_eq!(format_pg_cell("\\xdeadbeef"), "0xDEADBEEF");
        assert_eq!(format_pg_cell("hello"), "hello");
        assert_eq!(format_pg_cell(""), "");
        assert_eq!(format_pg_cell("\\x"), "\\x");
    }
}
