use roxmltree::{Document, Node};

use super::{
    ImportError, ParsedCandidate, clean_optional, fallback_name, new_temp_id,
    resolve_supported_engine, urls,
};

/// Parses `JetBrains` `DataGrip` `dataSources.xml` files or copied `<data-source>` XML snippets.
///
/// Checks `<driver-ref>`, `<jdbc-driver>`, and `<jdbc-url>` scheme FIRST for every
/// `<data-source>` node and fails fast if an unsupported database engine is found.
pub fn parse(content: &str) -> Result<Vec<ParsedCandidate>, ImportError> {
    let doc = Document::parse(content).map_err(|err| ImportError::ParseFailed {
        source_name: "DataGrip",
        details: err.to_string(),
    })?;

    let mut result = Vec::new();
    for node in doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "data-source")
    {
        let driver_ref = child_text(node, "driver-ref");
        let jdbc_driver = child_text(node, "jdbc-driver");
        let jdbc_url = child_text(node, "jdbc-url");

        let raw_engine = driver_ref
            .or_else(|| jdbc_url.and_then(extract_jdbc_scheme))
            .or(jdbc_driver)
            .unwrap_or("unknown");

        // Fail-fast engine check BEFORE parsing URL host, port, database, or user.
        let engine = resolve_supported_engine(raw_engine)?;

        let url_str = jdbc_url.ok_or_else(|| ImportError::ParseFailed {
            source_name: "DataGrip",
            details: "missing <jdbc-url> element in <data-source>".to_owned(),
        })?;

        let parsed = urls::parse_jdbc_url_with_engine(url_str, engine)?;
        let user = clean_optional(child_text(node, "user-name")).unwrap_or(parsed.user);
        let name = clean_optional(node.attribute("name"))
            .unwrap_or_else(|| fallback_name(engine, &parsed.host, parsed.database.as_deref()));

        result.push(ParsedCandidate {
            temp_id: new_temp_id(),
            engine,
            name,
            host: parsed.host,
            port: parsed.port,
            user,
            database: parsed.database,
            use_ssl: parsed.use_ssl,
            password: parsed.password,
        });
    }

    Ok(result)
}

fn child_text<'a>(node: Node<'a, 'a>, tag: &str) -> Option<&'a str> {
    node.children()
        .find(|c| c.is_element() && c.tag_name().name() == tag)
        .and_then(|c| c.text())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn extract_jdbc_scheme(url: &str) -> Option<&str> {
    let rest = url.trim().strip_prefix("jdbc:")?;
    if let Some(after_jtds) = rest.strip_prefix("jtds:") {
        after_jtds.split(':').next()
    } else {
        rest.split(':').next()
    }
}

#[cfg(test)]
mod tests {
    use db_core::DatabaseEngine;

    use super::*;

    #[test]
    fn parses_datagrip_xml_for_all_three_engines() -> Result<(), Box<dyn std::error::Error>> {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
        <project version="4">
          <component name="DataSourceManagerImpl" format="xml">
            <data-source source="LOCAL" name="DG MySQL">
              <driver-ref>mysql.8</driver-ref>
              <jdbc-driver>com.mysql.cj.jdbc.Driver</jdbc-driver>
              <jdbc-url>jdbc:mysql://127.0.0.1:3307/shop?useSSL=true&amp;serverTimezone=UTC</jdbc-url>
              <user-name>app_user</user-name>
            </data-source>
            <data-source source="LOCAL" name="DG Postgres">
              <driver-ref>postgresql</driver-ref>
              <jdbc-url>jdbc:postgresql://pg.local:5432/analytics?sslmode=require</jdbc-url>
              <user-name>postgres</user-name>
            </data-source>
            <data-source source="LOCAL" name="DG SQL Server">
              <driver-ref>sqlserver</driver-ref>
              <jdbc-url>jdbc:sqlserver://mssql.local:1434;databaseName=erp;encrypt=true</jdbc-url>
              <user-name>sa</user-name>
            </data-source>
          </component>
        </project>"#;

        let items = parse(xml)?;
        assert_eq!(items.len(), 3);

        assert_eq!(items[0].engine, DatabaseEngine::MySql);
        assert_eq!(items[0].name, "DG MySQL");
        assert_eq!(items[0].host, "127.0.0.1");
        assert_eq!(items[0].port, 3307);
        assert_eq!(items[0].database.as_deref(), Some("shop"));
        assert_eq!(items[0].user, "app_user");
        assert!(items[0].use_ssl);

        assert_eq!(items[1].engine, DatabaseEngine::Postgres);
        assert_eq!(items[1].port, 5432);
        assert!(items[1].use_ssl);

        assert_eq!(items[2].engine, DatabaseEngine::Mssql);
        assert_eq!(items[2].host, "mssql.local");
        assert_eq!(items[2].port, 1434);
        assert_eq!(items[2].database.as_deref(), Some("erp"));
        assert!(items[2].use_ssl);
        Ok(())
    }

    #[test]
    fn fails_fast_on_unsupported_oracle_driver_in_datagrip() {
        let xml = r#"<data-source source="LOCAL" name="Legacy Oracle">
          <driver-ref>oracle</driver-ref>
          <jdbc-url>jdbc:oracle:thin:@//ora.local:1521/ORCL</jdbc-url>
        </data-source>"#;

        let err = parse(xml);
        assert!(matches!(
            err,
            Err(ImportError::UnsupportedEngine { ref engine }) if engine == "oracle"
        ));
    }
}
