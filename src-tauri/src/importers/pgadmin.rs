use serde_json::Value;

use super::{
    ImportError, ParsedCandidate, clean_optional, default_port_for, fallback_name, new_temp_id,
    resolve_supported_engine,
};

/// Parses pgAdmin 4 `servers.json` exports.
///
/// pgAdmin 4 exports PostgreSQL servers under a top-level `"Servers"` object.
pub fn parse(content: &str) -> Result<Vec<ParsedCandidate>, ImportError> {
    let root: Value = serde_json::from_str(content).map_err(|err| ImportError::ParseFailed {
        source_name: "pgAdmin 4",
        details: err.to_string(),
    })?;

    let Some(servers) = root.get("Servers").and_then(Value::as_object) else {
        return Err(ImportError::ParseFailed {
            source_name: "pgAdmin 4",
            details: "expected a top-level \"Servers\" object".to_owned(),
        });
    };

    let mut result = Vec::with_capacity(servers.len());
    for (key, entry) in servers {
        let Some(obj) = entry.as_object() else {
            continue;
        };

        // Fail-fast engine check FIRST (pgAdmin defaults to postgresql, but honors explicit type if present).
        let raw_engine = obj
            .get("Engine")
            .or_else(|| obj.get("Type"))
            .and_then(Value::as_str)
            .unwrap_or("postgresql");
        let engine = resolve_supported_engine(raw_engine)?;

        let host = clean_optional(obj.get("Host").and_then(Value::as_str))
            .unwrap_or_else(|| "localhost".to_owned());
        let port = obj
            .get("Port")
            .and_then(|v| {
                v.as_u64()
                    .and_then(|n| u16::try_from(n).ok())
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u16>().ok()))
            })
            .filter(|&p| p > 0)
            .unwrap_or_else(|| default_port_for(engine));
        let user = clean_optional(obj.get("Username").and_then(Value::as_str)).unwrap_or_default();
        let database = clean_optional(obj.get("MaintenanceDB").and_then(Value::as_str));

        let ssl_mode = obj
            .get("SSLMode")
            .and_then(Value::as_str)
            .map(str::to_ascii_lowercase);
        let use_ssl = matches!(
            ssl_mode.as_deref(),
            Some("require" | "verify-ca" | "verify-full")
        );

        let name = clean_optional(obj.get("Name").and_then(Value::as_str))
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

#[cfg(test)]
mod tests {
    use db_core::DatabaseEngine;

    use super::*;

    #[test]
    fn parses_pgadmin_servers_json() -> Result<(), Box<dyn std::error::Error>> {
        let json = r#"{
          "Servers": {
            "1": {
              "Name": "Production PG",
              "Group": "Servers",
              "Host": "pg.prod.internal",
              "Port": 5432,
              "MaintenanceDB": "postgres",
              "Username": "admin",
              "SSLMode": "require"
            }
          }
        }"#;

        let items = parse(json)?;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].engine, DatabaseEngine::Postgres);
        assert_eq!(items[0].name, "Production PG");
        assert_eq!(items[0].host, "pg.prod.internal");
        assert_eq!(items[0].port, 5432);
        assert_eq!(items[0].user, "admin");
        assert_eq!(items[0].database.as_deref(), Some("postgres"));
        assert!(items[0].use_ssl);
        Ok(())
    }

    #[test]
    fn fails_fast_on_unsupported_engine_in_pgadmin_json() {
        let json =
            r#"{"Servers": {"1": {"Name": "Bad", "Engine": "oracle", "Host": "localhost"}}}"#;
        let err = parse(json);
        assert!(matches!(
            err,
            Err(ImportError::UnsupportedEngine { ref engine }) if engine == "oracle"
        ));
    }
}
