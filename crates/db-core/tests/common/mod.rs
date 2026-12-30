use std::path::PathBuf;

use db_core::{ConnectionConfig, DatabaseEngine, Session, SslMode};
use secrecy::SecretString;

pub fn test_config() -> ConnectionConfig {
    let port = std::env::var("MYSQL_PORT")
        .ok()
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(3307);
    let password = std::env::var("MYSQL_PASSWORD").unwrap_or_else(|_| "rsql_pass".to_owned());

    ConnectionConfig {
        engine: DatabaseEngine::MySql,
        host: "localhost".to_owned(),
        port,
        user: "rsql".to_owned(),
        password: SecretString::from(password),
        database: Some("rsql_test".to_owned()),
        ssl: SslMode::Disabled,
        extra_root_cert: None,
    }
}

#[allow(dead_code)]
pub fn test_ca_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("docker")
        .join("mysql")
        .join("certs")
        .join("ca.pem")
}

pub async fn connect_test_session() -> Session {
    let cfg = test_config();
    match Session::connect(cfg).await {
        Ok(session) => session,
        Err(err) => panic!(
            "cannot connect to test MySQL on localhost:3307 (start it with `./scripts/dev.ps1 up`): {err}"
        ),
    }
}
