use serde_json::Value;

use super::{
    ImportError, ParsedCandidate, clean_optional, fallback_name, new_temp_id, parse_port,
    resolve_supported_engine, urls,
};

/// Parses `DBeaver` `data-sources.json` files.
///
/// Checks the database engine (`provider` / `driver` / JDBC `url`) FIRST for every entry
/// and fails fast if an unsupported database engine is encountered.
pub fn parse(content: &str) -> Result<Vec<ParsedCandidate>, ImportError> {
    let root: Value = serde_json::from_str(content).map_err(|err| ImportError::ParseFailed {
        source_name: "DBeaver",
        details: err.to_string(),
    })?;

    let Some(connections) = root.get("connections").and_then(Value::as_object) else {
        return Err(ImportError::ParseFailed {
            source_name: "DBeaver",
            details: "expected a top-level \"connections\" object".to_owned(),
        });
    };

    let mut result = Vec::with_capacity(connections.len());
    for (key, entry) in connections {
        let Some(obj) = entry.as_object() else {
            continue;
        };

        let config = obj.get("configuration").and_then(Value::as_object);
        let raw_engine = obj
            .get("provider")
            .and_then(Value::as_str)
            .or_else(|| obj.get("driver").and_then(Value::as_str))
            .or_else(|| {
                config
                    .and_then(|c| c.get("url"))
                    .and_then(Value::as_str)
                    .and_then(extract_jdbc_engine_token)
            })
            .unwrap_or("unknown");

        // Fail-fast engine check BEFORE reading host, port, user, database, or SSL.
        let engine = resolve_supported_engine(raw_engine)?;

        let jdbc_url = config.and_then(|c| c.get("url")).and_then(Value::as_str);
        let url_fallback = jdbc_url.and_then(|u| urls::parse_jdbc_url_with_engine(u, engine).ok());

        let host = config
            .and_then(|c| c.get("host"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .or_else(|| url_fallback.as_ref().map(|u| u.host.clone()))
            .unwrap_or_else(|| "localhost".to_owned());

        let port_raw = config.and_then(|c| c.get("port")).and_then(|v| {
            v.as_str()
                .map(str::to_owned)
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        });
        let port = port_raw
            .as_deref()
            .and_then(|s| s.trim().parse::<u16>().ok())
            .filter(|&p| p > 0)
            .or_else(|| url_fallback.as_ref().map(|u| u.port))
            .unwrap_or_else(|| parse_port(None, engine));

        let user = config
            .and_then(|c| c.get("user"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .or_else(|| {
                url_fallback
                    .as_ref()
                    .map(|u| u.user.clone())
                    .filter(|u| !u.is_empty())
            })
            .unwrap_or_default();

        let database = clean_optional(
            config
                .and_then(|c| c.get("database"))
                .and_then(Value::as_str),
        )
        .or_else(|| url_fallback.as_ref().and_then(|u| u.database.clone()));

        let ssl_handler = config
            .and_then(|c| c.get("handlers"))
            .and_then(Value::as_object)
            .and_then(|h| {
                h.get("ssl")
                    .or_else(|| h.get("mysql_ssl"))
                    .or_else(|| h.get("postgre_ssl"))
            })
            .and_then(Value::as_object)
            .and_then(|s| s.get("enabled"))
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let use_ssl = ssl_handler || url_fallback.as_ref().is_some_and(|u| u.use_ssl);

        let name = clean_optional(obj.get("name").and_then(Value::as_str))
            .or_else(|| clean_optional(Some(key.as_str())))
            .unwrap_or_else(|| fallback_name(engine, &host, database.as_deref()));

        result.push(ParsedCandidate {
            temp_id: new_temp_id(),
            engine,
            name,
            host,
            port,
            user,
            database,
            use_ssl,
            password: None,
        });
    }

    Ok(result)
}

fn extract_jdbc_engine_token(url: &str) -> Option<&str> {
    let rest = url.trim().strip_prefix("jdbc:")?;
    rest.split(':').next().filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use db_core::DatabaseEngine;

    use super::*;

    #[test]
    fn parses_mysql_postgres_and_mssql_from_dbeaver() -> Result<(), Box<dyn std::error::Error>> {
        let json = r#"{
          "connections": {
            "mysql-1": {
              "provider": "mysql",
              "driver": "mysql8",
              "name": "Prod MySQL",
              "configuration": {
                "host": "db.prod.local",
                "port": "3306",
                "database": "orders",
                "user": "readonly",
                "handlers": { "mysql_ssl": { "enabled": true } }
              }
            },
            "pg-1": {
              "provider": "postgresql",
              "driver": "postgres-jdbc",
              "name": "Analytics PG",
              "configuration": {
                "host": "pg.internal",
                "port": 5433,
                "database": "warehouse",
                "user": "analyst"
              }
            },
            "mssql-1": {
              "provider": "sqlserver",
              "driver": "microsoft",
              "name": "ERP SQL Server",
              "configuration": {
                "host": "erp.internal",
                "port": "1433",
                "database": "erp_db",
                "user": "sa",
                "url": "jdbc:sqlserver://erp.internal:1433;databaseName=erp_db;encrypt=true"
              }
            }
          }
        }"#;

        let items = parse(json)?;
        assert_eq!(items.len(), 3);

        let mysql = items.iter().find(|c| c.name == "Prod MySQL");
        let Some(mysql) = mysql else {
            panic!("expected Prod MySQL");
        };
        assert_eq!(mysql.engine, DatabaseEngine::MySql);
        assert_eq!(mysql.host, "db.prod.local");
        assert_eq!(mysql.port, 3306);
        assert_eq!(mysql.user, "readonly");
        assert_eq!(mysql.database.as_deref(), Some("orders"));
        assert!(mysql.use_ssl);
        assert!(mysql.password.is_none());

        let pg = items.iter().find(|c| c.name == "Analytics PG");
        let Some(pg) = pg else {
            panic!("expected Analytics PG");
        };
        assert_eq!(pg.engine, DatabaseEngine::Postgres);
        assert_eq!(pg.port, 5433);
        assert!(!pg.use_ssl);

        let sql_server = items.iter().find(|c| c.name == "ERP SQL Server");
        let Some(sql_server) = sql_server else {
            panic!("expected ERP SQL Server");
        };
        assert_eq!(sql_server.engine, DatabaseEngine::Mssql);
        assert!(sql_server.use_ssl);
        Ok(())
    }

    #[test]
    fn fails_fast_on_unsupported_engine_in_dbeaver() {
        let json = r#"{
          "connections": {
            "sqlite-1": {
              "provider": "sqlite",
              "driver": "sqlite_jdbc",
              "name": "Local SQLite",
              "configuration": { "database": "/tmp/app.db" }
            }
          }
        }"#;

        let err = parse(json);
        assert!(matches!(
            err,
            Err(ImportError::UnsupportedEngine { ref engine }) if engine == "sqlite"
        ));
    }
}
