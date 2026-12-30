use db_core::{ConnectionConfig, DatabaseEngine, DbError, Session, SslMode};
use secrecy::SecretString;

#[tokio::main]
async fn main() -> Result<(), DbError> {
    let sql = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "SELECT * FROM users".to_owned());

    let port = std::env::var("MYSQL_PORT")
        .ok()
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(3307);
    let password = std::env::var("MYSQL_PASSWORD").unwrap_or_else(|_| "rsql_pass".to_owned());

    let cfg = ConnectionConfig {
        engine: DatabaseEngine::MySql,
        host: "localhost".to_owned(),
        port,
        user: "rsql".to_owned(),
        password: SecretString::from(password),
        database: Some("rsql_test".to_owned()),
        ssl: SslMode::Disabled,
        extra_root_cert: None,
    };

    let mut session = Session::connect(cfg).await?;
    let res = session.execute(&sql).await?;

    if res.columns.is_empty() {
        println!(
            "{} affected rows · {} ms",
            res.affected_rows, res.elapsed_ms
        );
        return Ok(());
    }

    println!("{}", res.columns.join(" | "));
    for row in &res.rows {
        let cells: Vec<&str> = row.iter().map(|c| c.as_deref().unwrap_or("NULL")).collect();
        println!("{}", cells.join(" | "));
    }
    let suffix = if res.truncated {
        " (showing first 1000 rows)"
    } else {
        ""
    };
    println!("{} rows · {} ms{suffix}", res.rows.len(), res.elapsed_ms);
    Ok(())
}
