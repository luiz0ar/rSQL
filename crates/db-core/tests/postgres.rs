use std::time::{Duration, Instant};

use db_core::{ConnectionConfig, DatabaseEngine, DbError, MAX_ROWS, Session, SslMode};
use secrecy::SecretString;

fn pg_test_config() -> ConnectionConfig {
    let port = std::env::var("POSTGRES_PORT")
        .ok()
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(5433);
    let password = std::env::var("POSTGRES_PASSWORD").unwrap_or_else(|_| "rsql_pass".to_owned());

    ConnectionConfig {
        engine: DatabaseEngine::Postgres,
        host: "localhost".to_owned(),
        port,
        user: "rsql".to_owned(),
        password: SecretString::from(password),
        database: Some("rsql_test".to_owned()),
        ssl: SslMode::Disabled,
        extra_root_cert: None,
    }
}

async fn connect_pg_session() -> Session {
    let cfg = pg_test_config();
    match Session::connect(cfg).await {
        Ok(session) => session,
        Err(err) => panic!(
            "cannot connect to test PostgreSQL on localhost:5433 (start it with `./scripts/dev.ps1 up`): {err}"
        ),
    }
}

#[tokio::test]
async fn pg_returns_rows_when_select() -> Result<(), DbError> {
    let mut session = connect_pg_session().await;
    let res = session
        .execute("SELECT id, name FROM users ORDER BY id")
        .await?;

    assert_eq!(res.columns, vec!["id", "name"]);
    assert_eq!(res.rows.len(), 3);
    assert_eq!(
        res.rows[0],
        vec![Some("1".to_owned()), Some("Ana".to_owned())]
    );
    assert_eq!(
        res.rows[1],
        vec![Some("2".to_owned()), Some("Bruno".to_owned())]
    );
    assert_eq!(res.rows[2], vec![Some("3".to_owned()), Some(String::new())]);
    assert!(!res.truncated);
    Ok(())
}

#[tokio::test]
async fn pg_distinguishes_null_from_empty() -> Result<(), DbError> {
    let mut session = connect_pg_session().await;
    let null_res = session
        .execute("SELECT bio FROM users WHERE id = 2")
        .await?;
    assert_eq!(null_res.rows, vec![vec![None]]);

    let empty_res = session
        .execute("SELECT name, bio FROM users WHERE id = 3")
        .await?;
    assert_eq!(
        empty_res.rows,
        vec![vec![Some(String::new()), Some(String::new())]]
    );
    Ok(())
}

#[tokio::test]
async fn pg_renders_bytea_as_uppercase_hex() -> Result<(), DbError> {
    let mut session = connect_pg_session().await;
    let res = session
        .execute("SELECT avatar FROM users WHERE id = 1")
        .await?;

    assert_eq!(res.columns, vec!["avatar"]);
    assert_eq!(res.rows, vec![vec![Some("0xDEADBEEF".to_owned())]]);
    Ok(())
}

#[tokio::test]
async fn pg_reports_affected_rows_when_update() -> Result<(), DbError> {
    let mut session = connect_pg_session().await;
    session
        .execute("CREATE TEMP TABLE tmp_items (id INT PRIMARY KEY, label VARCHAR(32))")
        .await?;
    let inserted = session
        .execute("INSERT INTO tmp_items (id, label) VALUES (1, 'a'), (2, 'b')")
        .await?;
    assert_eq!(inserted.columns, Vec::<String>::new());
    assert_eq!(inserted.affected_rows, 2);

    let updated = session
        .execute("UPDATE tmp_items SET label = 'z' WHERE id <= 2")
        .await?;
    assert_eq!(updated.columns, Vec::<String>::new());
    assert_eq!(updated.affected_rows, 2);
    Ok(())
}

#[tokio::test]
async fn pg_returns_server_error_and_stays_usable() -> Result<(), DbError> {
    let mut session = connect_pg_session().await;
    let err = session.execute("SELEC 1").await;

    match err {
        Err(DbError::PostgresServer { sqlstate, message }) => {
            assert_eq!(sqlstate, "42601");
            assert_ne!(message, "");
        }
        other => panic!("expected DbError::PostgresServer(42601), got {other:?}"),
    }

    let followup = session.execute("SELECT 1 AS ok").await?;
    assert_eq!(followup.rows, vec![vec![Some("1".to_owned())]]);
    Ok(())
}

#[tokio::test]
async fn pg_truncates_at_1000_rows_and_stays_usable() -> Result<(), DbError> {
    let mut session = connect_pg_session().await;
    let res = session.execute("SELECT id, n FROM big_table").await?;

    assert_eq!(res.rows.len(), MAX_ROWS);
    assert!(res.truncated);

    let next = session.execute("SELECT 42 AS answer").await?;
    assert_eq!(next.rows, vec![vec![Some("42".to_owned())]]);
    assert!(!next.truncated);
    Ok(())
}

#[tokio::test]
async fn pg_cancels_long_query() -> Result<(), DbError> {
    let mut session = connect_pg_session().await;
    let handle = session.cancel_handle();

    let started = Instant::now();
    let cancel_task = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        handle.cancel().await
    });

    let exec_res = session.execute("SELECT pg_sleep(30)").await;
    let cancel_res = cancel_task.await;

    assert!(
        matches!(cancel_res, Ok(Ok(()))),
        "cancel task failed: {cancel_res:?}"
    );
    assert!(
        matches!(exec_res, Err(DbError::Cancelled)),
        "expected Cancelled, got {exec_res:?}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "cancellation took too long: {:?}",
        started.elapsed()
    );

    let followup = session.execute("SELECT 1 AS alive").await?;
    assert_eq!(followup.rows, vec![vec![Some("1".to_owned())]]);
    Ok(())
}

#[tokio::test]
async fn pg_lists_schemas_tables_and_describes_users() -> Result<(), DbError> {
    let mut session = connect_pg_session().await;

    let schemas = session.list_databases().await?;
    assert!(
        schemas.iter().any(|s| s == "public"),
        "expected public in {schemas:?}"
    );

    let tables = session.list_tables("public").await?;
    let names: Vec<&str> = tables.iter().map(|t| t.name.as_str()).collect();
    assert!(names.contains(&"users"), "expected users in {names:?}");
    assert!(
        names.contains(&"big_table"),
        "expected big_table in {names:?}"
    );

    let details = session.describe_table("public", "users").await?;
    assert_eq!(details.database, "public");
    assert_eq!(details.table, "users");
    let col_names: Vec<&str> = details.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(col_names, vec!["id", "name", "bio", "avatar"]);
    assert_eq!(details.columns[0].key, "PRI");
    assert!(!details.columns[0].nullable);
    assert!(details.columns[2].nullable);
    assert!(
        details
            .indexes
            .iter()
            .any(|idx| idx.unique && idx.columns == vec!["id"]),
        "expected unique PK index on id in {:?}",
        details.indexes
    );

    let preview = session.preview_table("public", "big_table").await?;
    assert_eq!(preview.rows.len(), MAX_ROWS);
    assert!(preview.truncated);

    let missing = session.preview_table("public", "does_not_exist_xyz").await;
    assert!(matches!(
        missing,
        Err(DbError::PostgresServer { ref sqlstate, .. }) if sqlstate == "42P01"
    ));
    Ok(())
}
