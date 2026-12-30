use secrecy::SecretString;
use serde_json::Value;

use super::{
    ImportError, ParsedCandidate, clean_optional, default_port_for, fallback_name, new_temp_id,
    resolve_supported_engine,
};

/// Parses Beekeeper Studio JSON exports (array of `saved_connection` records, or an object
/// containing a `connections` array / a single connection object).
///
/// Validates `connectionType` FIRST for every entry and fails fast on unsupported engines.
pub fn parse(content: &str) -> Result<Vec<ParsedCandidate>, ImportError> {
    let root: Value = serde_json::from_str(content).map_err(|err| ImportError::ParseFailed {
        source_name: "Beekeeper Studio",
        details: err.to_string(),
    })?;

    let rows: Vec<&Value> = if let Some(arr) = root.as_array() {
        arr.iter().collect()
    } else if let Some(arr) = root.get("connections").and_then(Value::as_array) {
        arr.iter().collect()
    } else if root.is_object() {
        vec![&root]
    } else {
        return Err(ImportError::ParseFailed {
            source_name: "Beekeeper Studio",
            details: "expected a JSON array of saved_connection records".to_owned(),
        });
    };

    let mut result = Vec::with_capacity(rows.len());
    for entry in rows {
        let Some(obj) = entry.as_object() else {
            continue;
        };

        let raw_engine = obj
            .get("connectionType")
            .or_else(|| obj.get("connection_type"))
            .or_else(|| obj.get("type"))
            .and_then(Value::as_str)
            .unwrap_or("unknown");

        // Fail-fast engine check BEFORE reading host, port, user, database, or SSL.
        let engine = resolve_supported_engine(raw_engine)?;

        let host = clean_optional(obj.get("host").and_then(Value::as_str))
            .unwrap_or_else(|| "localhost".to_owned());

        let port = obj
            .get("port")
            .and_then(|v| {
                v.as_u64()
                    .and_then(|n| u16::try_from(n).ok())
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u16>().ok()))
            })
            .filter(|&p| p > 0)
            .unwrap_or_else(|| default_port_for(engine));

        let user = clean_optional(
            obj.get("username")
                .or_else(|| obj.get("user"))
                .and_then(Value::as_str),
        )
        .unwrap_or_default();

        let database = clean_optional(
            obj.get("defaultDatabase")
                .or_else(|| obj.get("default_database"))
                .or_else(|| obj.get("database"))
                .and_then(Value::as_str),
        );

        let use_ssl = obj
            .get("ssl")
            .and_then(|v| {
                v.as_bool()
                    .or_else(|| v.as_u64().map(|n| n != 0))
                    .or_else(|| {
                        v.as_str()
                            .map(|s| s.eq_ignore_ascii_case("true") || s == "1")
                    })
            })
            .unwrap_or(false);

        let password =
            clean_optional(obj.get("password").and_then(Value::as_str)).map(SecretString::from);

        let name = clean_optional(obj.get("name").and_then(Value::as_str))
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
            password,
        });
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use db_core::DatabaseEngine;
    use secrecy::ExposeSecret;

    use super::*;

    #[test]
    fn parses_beekeeper_saved_connection_json() -> Result<(), Box<dyn std::error::Error>> {
        let json = r#"[
          {
            "name": "Staging PG",
            "connectionType": "postgresql",
            "host": "pg.staging.internal",
            "port": 5432,
            "username": "deploy",
            "defaultDatabase": "app",
            "ssl": true
          },
          {
            "name": "Local MSSQL",
            "connectionType": "sqlserver",
            "host": "localhost",
            "port": "1434",
            "username": "sa",
            "defaultDatabase": "rsql_test",
            "password": "inline_secret",
            "ssl": 0
          }
        ]"#;

        let items = parse(json)?;
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].engine, DatabaseEngine::Postgres);
        assert!(items[0].use_ssl);
        assert!(items[0].password.is_none());

        assert_eq!(items[1].engine, DatabaseEngine::Mssql);
        assert_eq!(items[1].port, 1434);
        assert!(!items[1].use_ssl);
        assert_eq!(
            items[1].password.as_ref().map(ExposeSecret::expose_secret),
            Some("inline_secret")
        );
        Ok(())
    }

    #[test]
    fn fails_fast_on_sqlite_in_beekeeper_json() {
        let json =
            r#"[{"name": "Local", "connectionType": "sqlite", "defaultDatabase": "app.db"}]"#;
        let err = parse(json);
        assert!(matches!(
            err,
            Err(ImportError::UnsupportedEngine { ref engine }) if engine == "sqlite"
        ));
    }
}
