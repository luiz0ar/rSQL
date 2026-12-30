use std::collections::BTreeMap;

use super::{
    ImportError, ParsedCandidate, clean_optional, default_port_for, fallback_name, new_temp_id,
    parse_port, resolve_supported_engine,
};

/// Parses `HeidiSQL` exported settings (`.txt` using `<|||>` delimiter or `portable_settings.txt`
/// using `key=value` lines).
///
/// Validates `NetType` FIRST for every server entry and fails fast if an unsupported
/// database type (e.g., SQLite / Interbase / Firebird) is encountered.
pub fn parse(content: &str) -> Result<Vec<ParsedCandidate>, ImportError> {
    let mut servers: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }

        let Some((path, value)) = split_heidi_line(line) else {
            continue;
        };

        let Some(rest) = path.strip_prefix("Servers\\") else {
            continue;
        };
        let Some((session_name, key)) = rest.rsplit_once('\\') else {
            continue;
        };
        if session_name.is_empty() || key.is_empty() {
            continue;
        }

        servers
            .entry(session_name.to_owned())
            .or_default()
            .insert(key.to_ascii_lowercase(), value.to_owned());
    }

    let mut result = Vec::with_capacity(servers.len());
    for (session_name, props) in servers {
        // Skip folder-only entries that have neither Host nor NetType.
        if !props.contains_key("host") && !props.contains_key("nettype") {
            continue;
        }

        let net_type_raw = props.get("nettype").map_or("0", String::as_str);
        let engine_token = map_heidi_net_type(net_type_raw);

        // Fail-fast engine check BEFORE reading host, port, user, database, or SSL.
        let engine = resolve_supported_engine(engine_token)?;

        let host = clean_optional(props.get("host").map(String::as_str))
            .unwrap_or_else(|| "localhost".to_owned());
        let port = parse_port(props.get("port").map(String::as_str), engine);
        let user = clean_optional(props.get("user").map(String::as_str)).unwrap_or_default();

        // HeidiSQL stores multiple databases separated by `;` — pick the first one.
        let database = props
            .get("databases")
            .and_then(|dbs| dbs.split(';').map(str::trim).find(|s| !s.is_empty()))
            .map(str::to_owned);

        let use_ssl = matches!(
            props
                .get("ssl_active")
                .or_else(|| props.get("use_ssl"))
                .map(String::as_str),
            Some("1" | "true" | "TRUE")
        );

        let display_name = session_name
            .rsplit('\\')
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map_or_else(
                || fallback_name(engine, &host, database.as_deref()),
                str::to_owned,
            );

        result.push(ParsedCandidate {
            temp_id: new_temp_id(),
            engine,
            name: display_name,
            host,
            port: if port == 0 {
                default_port_for(engine)
            } else {
                port
            },
            user,
            database,
            use_ssl,
            password: None,
        });
    }

    Ok(result)
}

fn split_heidi_line(line: &str) -> Option<(&str, &str)> {
    if let Some((path, rest)) = line.split_once("<|||>") {
        // Exported format: `Path<|||>TypeCode<|||>Value`
        if let Some((_type_code, value)) = rest.split_once("<|||>") {
            return Some((path.trim(), value.trim()));
        }
        return Some((path.trim(), rest.trim()));
    }
    line.split_once('=').map(|(k, v)| (k.trim(), v.trim()))
}

fn map_heidi_net_type(net_type: &str) -> &str {
    match net_type.trim() {
        "0" | "1" | "2" => "mysql",
        "3" | "4" | "5" | "6" | "7" => "mssql",
        "8" | "9" => "postgres",
        "10" | "11" => "sqlite",
        "12" | "13" => "interbase",
        "14" | "15" => "firebird",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use db_core::DatabaseEngine;

    use super::*;

    #[test]
    fn parses_heidisql_delimited_and_equals_formats() -> Result<(), Box<dyn std::error::Error>> {
        let input = r"
Servers\Prod MySQL\NetType<|||>3<|||>0
Servers\Prod MySQL\Host<|||>1<|||>10.0.0.5
Servers\Prod MySQL\Port<|||>3<|||>3307
Servers\Prod MySQL\User<|||>1<|||>admin
Servers\Prod MySQL\Databases<|||>1<|||>billing;logs
Servers\Prod MySQL\SSL_Active<|||>3<|||>1

Servers\Local PG\NetType=8
Servers\Local PG\Host=localhost
Servers\Local PG\Port=5433
Servers\Local PG\User=rsql
Servers\Local PG\Databases=rsql_test

Servers\Folder\ERP MSSQL\NetType=4
Servers\Folder\ERP MSSQL\Host=sql.corp.local
Servers\Folder\ERP MSSQL\Port=1433
Servers\Folder\ERP MSSQL\User=sa
";

        let items = parse(input)?;
        assert_eq!(items.len(), 3);

        let mysql = items.iter().find(|c| c.name == "Prod MySQL");
        let Some(mysql) = mysql else {
            panic!("expected Prod MySQL");
        };
        assert_eq!(mysql.engine, DatabaseEngine::MySql);
        assert_eq!(mysql.host, "10.0.0.5");
        assert_eq!(mysql.port, 3307);
        assert_eq!(mysql.database.as_deref(), Some("billing"));
        assert!(mysql.use_ssl);

        let pg = items.iter().find(|c| c.name == "Local PG");
        let Some(pg) = pg else {
            panic!("expected Local PG");
        };
        assert_eq!(pg.engine, DatabaseEngine::Postgres);
        assert_eq!(pg.port, 5433);

        let sql_server = items.iter().find(|c| c.name == "ERP MSSQL");
        let Some(sql_server) = sql_server else {
            panic!("expected ERP MSSQL");
        };
        assert_eq!(sql_server.engine, DatabaseEngine::Mssql);
        assert_eq!(sql_server.port, 1433);
        Ok(())
    }

    #[test]
    fn fails_fast_on_sqlite_net_type_in_heidisql() {
        let input = r"
Servers\Local SQLite\NetType<|||>3<|||>10
Servers\Local SQLite\Host<|||>1<|||>C:\data\test.sqlite
";

        let err = parse(input);
        assert!(matches!(
            err,
            Err(ImportError::UnsupportedEngine { ref engine }) if engine == "sqlite"
        ));
    }
}
