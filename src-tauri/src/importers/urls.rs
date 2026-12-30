use db_core::DatabaseEngine;
use secrecy::SecretString;
use url::Url;

use super::{
    ImportError, ParsedCandidate, clean_optional, default_port_for, fallback_name, new_temp_id,
    resolve_supported_engine,
};

/// Returns `true` if `content` looks like one or more connection URLs or `.env` lines
/// containing a URL with `://` or `jdbc:`.
#[must_use]
pub fn looks_like_url_input(content: &str) -> bool {
    content.lines().any(|raw| {
        let line = strip_env_prefix(raw.trim()).1;
        let trimmed = strip_quotes(line);
        trimmed.contains("://") || trimmed.starts_with("jdbc:")
    })
}

/// Parses one or more connection URLs (plain lines or `.env` `KEY=VALUE` lines).
///
/// Checks the URL scheme FIRST on every non-comment line and fails fast on any
/// unsupported database scheme (e.g. `mongodb://`, `redis://`, `sqlite://`).
pub fn parse(content: &str) -> Result<Vec<ParsedCandidate>, ImportError> {
    let mut result = Vec::new();

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let (env_key, raw_value) = strip_env_prefix(trimmed);
        let value = strip_quotes(raw_value);
        if value.is_empty() {
            continue;
        }

        // Skip unrelated `.env` keys that do not look like database URLs.
        if env_key.is_some() && !value.contains("://") && !value.starts_with("jdbc:") {
            continue;
        }

        let mut candidate = if value.starts_with("jdbc:") {
            parse_jdbc_url(value)?
        } else {
            parse_standard_url(value)?
        };

        if let Some(key) = env_key {
            key.clone_into(&mut candidate.name);
        }
        result.push(candidate);
    }

    Ok(result)
}

/// Parses a JDBC URL when the engine has already been validated by the caller.
pub(crate) fn parse_jdbc_url_with_engine(
    jdbc_url: &str,
    engine: DatabaseEngine,
) -> Result<ParsedCandidate, ImportError> {
    let rest = jdbc_url
        .trim()
        .strip_prefix("jdbc:")
        .unwrap_or(jdbc_url.trim());

    if engine == DatabaseEngine::Mssql && rest.to_ascii_lowercase().starts_with("sqlserver://") {
        return parse_sqlserver_jdbc(rest);
    }

    let normalized = rest.strip_prefix("jtds:").unwrap_or(rest);
    parse_standard_url_with_engine(normalized, engine)
}

fn parse_jdbc_url(jdbc_url: &str) -> Result<ParsedCandidate, ImportError> {
    let rest = jdbc_url
        .trim()
        .strip_prefix("jdbc:")
        .ok_or_else(|| ImportError::ParseFailed {
            source_name: "Connection URL",
            details: "expected jdbc: prefix".to_owned(),
        })?;

    let raw_scheme = rest
        .strip_prefix("jtds:")
        .unwrap_or(rest)
        .split(':')
        .next()
        .unwrap_or("unknown");

    // Fail-fast engine check BEFORE parsing host/port/params.
    let engine = resolve_supported_engine(raw_scheme)?;
    parse_jdbc_url_with_engine(jdbc_url, engine)
}

fn parse_standard_url(raw: &str) -> Result<ParsedCandidate, ImportError> {
    let Some((scheme, _)) = raw.split_once("://") else {
        return Err(ImportError::ParseFailed {
            source_name: "Connection URL",
            details: format!("expected a URL with scheme:// (got \"{raw}\")"),
        });
    };

    // Fail-fast engine check BEFORE parsing URL components.
    let engine = resolve_supported_engine(scheme)?;
    parse_standard_url_with_engine(raw, engine)
}

fn parse_standard_url_with_engine(
    raw: &str,
    engine: DatabaseEngine,
) -> Result<ParsedCandidate, ImportError> {
    let parsed = Url::parse(raw).map_err(|err| ImportError::ParseFailed {
        source_name: "Connection URL",
        details: err.to_string(),
    })?;

    let host = parsed
        .host_str()
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .unwrap_or("localhost")
        .to_owned();
    let port = parsed.port().unwrap_or_else(|| default_port_for(engine));
    let user = percent_decode(parsed.username());
    let password = parsed
        .password()
        .map(percent_decode)
        .filter(|pw| !pw.is_empty())
        .map(SecretString::from);

    let database = clean_optional(Some(parsed.path().trim_start_matches('/')));

    let mut use_ssl = false;
    for (k, v) in parsed.query_pairs() {
        let key = k.to_ascii_lowercase();
        let val = v.to_ascii_lowercase();
        if (matches!(key.as_str(), "ssl" | "usessl" | "encrypt")
            && matches!(val.as_str(), "true" | "1" | "yes" | "required"))
            || (key == "sslmode" && matches!(val.as_str(), "require" | "verify-ca" | "verify-full"))
        {
            use_ssl = true;
        }
    }

    let name = fallback_name(engine, &host, database.as_deref());

    Ok(ParsedCandidate {
        temp_id: new_temp_id(),
        engine,
        name,
        host,
        port,
        user,
        database,
        use_ssl,
        password,
    })
}

fn parse_sqlserver_jdbc(rest: &str) -> Result<ParsedCandidate, ImportError> {
    // Format: `sqlserver://host[:port][;databaseName=db;user=u;password=p;encrypt=true]`
    let without_scheme =
        rest.get("sqlserver://".len()..)
            .ok_or_else(|| ImportError::ParseFailed {
                source_name: "SQL Server JDBC URL",
                details: "invalid sqlserver:// URL".to_owned(),
            })?;

    let mut segments = without_scheme.split(';');
    let authority = segments.next().unwrap_or_default().trim();

    let (host_part, port) = if let Some((h, p)) = authority.rsplit_once(':') {
        let parsed_port = p
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|&n| n > 0)
            .unwrap_or_else(|| default_port_for(DatabaseEngine::Mssql));
        (h.trim(), parsed_port)
    } else {
        (authority, default_port_for(DatabaseEngine::Mssql))
    };

    // Strip named instance suffix if present (e.g. `localhost\SQLEXPRESS` -> `localhost`).
    let host = host_part
        .split('\\')
        .next()
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .unwrap_or("localhost")
        .to_owned();

    let mut database: Option<String> = None;
    let mut user = String::new();
    let mut password: Option<SecretString> = None;
    let mut use_ssl = false;

    for pair in segments {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "databasename" | "database" if !val.is_empty() => database = Some(val.to_owned()),
            "user" | "username" if !val.is_empty() => val.clone_into(&mut user),
            "password" if !val.is_empty() => password = Some(SecretString::from(val.to_owned())),
            "encrypt" => {
                use_ssl = matches!(val.to_ascii_lowercase().as_str(), "true" | "1" | "strict");
            }
            _ => {}
        }
    }

    let name = fallback_name(DatabaseEngine::Mssql, &host, database.as_deref());
    Ok(ParsedCandidate {
        temp_id: new_temp_id(),
        engine: DatabaseEngine::Mssql,
        name,
        host,
        port,
        user,
        database,
        use_ssl,
        password,
    })
}

fn strip_env_prefix(line: &str) -> (Option<&str>, &str) {
    let cleaned = line.strip_prefix("export ").map_or(line, str::trim);
    let Some((left, right)) = cleaned.split_once('=') else {
        return (None, cleaned);
    };
    let key = left.trim();
    if !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        && !key.contains("://")
    {
        (Some(key), right.trim())
    } else {
        (None, cleaned)
    }
}

fn strip_quotes(value: &str) -> &str {
    let bytes = value.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

fn percent_decode(input: &str) -> String {
    let mut out = Vec::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use secrecy::ExposeSecret;

    use super::*;

    #[test]
    fn parses_env_and_plain_urls_for_supported_engines() -> Result<(), Box<dyn std::error::Error>> {
        let input = r#"
# App databases
DATABASE_URL="postgresql://rsql:p%40ss@localhost:5433/rsql_test?sslmode=require"
mysql://root@127.0.0.1:3307/shop?useSSL=true
MSSQL_URL=jdbc:sqlserver://erp.local:1434;databaseName=erp_db;user=sa;encrypt=true
APP_ENV=production
"#;

        let items = parse(input)?;
        assert_eq!(items.len(), 3);

        assert_eq!(items[0].name, "DATABASE_URL");
        assert_eq!(items[0].engine, DatabaseEngine::Postgres);
        assert_eq!(items[0].host, "localhost");
        assert_eq!(items[0].port, 5433);
        assert_eq!(items[0].user, "rsql");
        assert_eq!(
            items[0].password.as_ref().map(ExposeSecret::expose_secret),
            Some("p@ss")
        );
        assert_eq!(items[0].database.as_deref(), Some("rsql_test"));
        assert!(items[0].use_ssl);

        assert_eq!(items[1].engine, DatabaseEngine::MySql);
        assert_eq!(items[1].port, 3307);
        assert!(items[1].use_ssl);
        assert!(items[1].password.is_none());

        assert_eq!(items[2].name, "MSSQL_URL");
        assert_eq!(items[2].engine, DatabaseEngine::Mssql);
        assert_eq!(items[2].port, 1434);
        assert_eq!(items[2].database.as_deref(), Some("erp_db"));
        assert!(items[2].use_ssl);
        Ok(())
    }

    #[test]
    fn fails_fast_on_unsupported_url_scheme() {
        let input = "mongodb://user:pass@cluster.local:27017/app";
        let err = parse(input);
        assert!(matches!(
            err,
            Err(ImportError::UnsupportedEngine { ref engine }) if engine == "mongodb"
        ));
    }
}
