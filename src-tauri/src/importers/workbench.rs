use roxmltree::{Document, Node};

use super::{
    ImportError, ParsedCandidate, clean_optional, fallback_name, new_temp_id, parse_port,
    resolve_supported_engine,
};

/// Parses MySQL Workbench `connections.xml` files.
///
/// Validates the driver/engine FIRST for every `db.mgmt.Connection` element and fails fast
/// if a non-supported driver is encountered.
pub fn parse(content: &str) -> Result<Vec<ParsedCandidate>, ImportError> {
    let doc = Document::parse(content).map_err(|err| ImportError::ParseFailed {
        source_name: "MySQL Workbench",
        details: err.to_string(),
    })?;

    let mut result = Vec::new();
    for node in doc.descendants().filter(|n| {
        n.is_element()
            && n.tag_name().name() == "value"
            && n.attribute("struct-name") == Some("db.mgmt.Connection")
    }) {
        let driver = direct_key_text(node, "driver").unwrap_or("mysql");
        let raw_engine = if driver.contains("Mysql") || driver.contains("mysql") {
            "mysql"
        } else {
            driver
        };

        // Fail-fast engine check BEFORE reading host, port, user, schema, or SSL.
        let engine = resolve_supported_engine(raw_engine)?;

        let params = node
            .children()
            .find(|c| c.is_element() && c.attribute("key") == Some("parameterValues"));

        let host = clean_optional(params.and_then(|p| direct_key_text(p, "hostName")))
            .unwrap_or_else(|| "localhost".to_owned());
        let port = parse_port(params.and_then(|p| direct_key_text(p, "port")), engine);
        let user =
            clean_optional(params.and_then(|p| direct_key_text(p, "userName"))).unwrap_or_default();
        let database = clean_optional(params.and_then(|p| direct_key_text(p, "schema")));

        // MySQL Workbench `useSSL`: 0/1 = disabled/if available, 2+ = require / verify.
        let use_ssl = params
            .and_then(|p| direct_key_text(p, "useSSL"))
            .and_then(|v| v.parse::<u8>().ok())
            .is_some_and(|v| v >= 2);

        let name = clean_optional(direct_key_text(node, "name"))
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

fn direct_key_text<'a>(node: Node<'a, 'a>, key: &str) -> Option<&'a str> {
    node.children()
        .find(|c| c.is_element() && c.attribute("key") == Some(key))
        .and_then(|c| c.text())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use db_core::DatabaseEngine;

    use super::*;

    #[test]
    fn parses_mysql_workbench_connections_xml() -> Result<(), Box<dyn std::error::Error>> {
        let xml = r#"<?xml version="1.0"?>
        <data grt_format="2.0">
          <value _ptr_="0x1" type="list" content-type="object" content-struct-name="db.mgmt.Connection">
            <value type="object" struct-name="db.mgmt.Connection" id="abc">
              <link type="object" struct-name="db.mgmt.Driver" key="driver">com.mysql.rdbms.mysql.driver.native</link>
              <value type="string" key="name">Local Workbench</value>
              <value type="dict" key="parameterValues">
                <value type="string" key="hostName">127.0.0.1</value>
                <value type="int" key="port">3307</value>
                <value type="string" key="userName">rsql</value>
                <value type="string" key="schema">rsql_test</value>
                <value type="int" key="useSSL">2</value>
              </value>
            </value>
          </value>
        </data>"#;

        let items = parse(xml)?;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].engine, DatabaseEngine::MySql);
        assert_eq!(items[0].name, "Local Workbench");
        assert_eq!(items[0].host, "127.0.0.1");
        assert_eq!(items[0].port, 3307);
        assert_eq!(items[0].user, "rsql");
        assert_eq!(items[0].database.as_deref(), Some("rsql_test"));
        assert!(items[0].use_ssl);
        Ok(())
    }

    #[test]
    fn fails_fast_on_unsupported_driver_in_workbench_xml() {
        let xml = r#"<data grt_format="2.0">
          <value type="object" struct-name="db.mgmt.Connection">
            <link type="object" key="driver">com.oracle.driver.thin</link>
            <value type="string" key="name">Oracle</value>
          </value>
        </data>"#;

        let err = parse(xml);
        assert!(matches!(err, Err(ImportError::UnsupportedEngine { .. })));
    }
}
