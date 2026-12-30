mod common;

use std::time::{Duration, Instant};

use db_core::{DbError, MAX_ROWS, Session, SslMode};
use secrecy::SecretString;

#[tokio::test]
async fn returns_rows_when_select() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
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
async fn returns_none_when_value_is_null() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let res = session
        .execute("SELECT bio FROM users WHERE id = 2")
        .await?;

    assert_eq!(res.columns, vec!["bio"]);
    assert_eq!(res.rows, vec![vec![None]]);
    Ok(())
}

#[tokio::test]
async fn distinguishes_empty_from_null() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let res = session
        .execute("SELECT name, bio FROM users WHERE id = 3")
        .await?;

    assert_eq!(
        res.rows,
        vec![vec![Some(String::new()), Some(String::new())]]
    );
    assert_ne!(res.rows[0][0], None);
    Ok(())
}

#[tokio::test]
async fn renders_binary_as_hex() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let res = session
        .execute("SELECT avatar FROM users WHERE id = 1")
        .await?;

    assert_eq!(res.columns, vec!["avatar"]);
    assert_eq!(res.rows, vec![vec![Some("0xDEADBEEF".to_owned())]]);
    Ok(())
}

#[tokio::test]
async fn reports_affected_rows_when_update() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    session
        .execute("CREATE TEMPORARY TABLE tmp_items (id INT PRIMARY KEY, label VARCHAR(32))")
        .await?;
    let inserted = session
        .execute("INSERT INTO tmp_items (id, label) VALUES (1, 'a'), (2, 'b')")
        .await?;
    assert_eq!(inserted.columns, Vec::<String>::new());
    assert_eq!(inserted.rows, Vec::<Vec<Option<String>>>::new());
    assert_eq!(inserted.affected_rows, 2);

    let updated = session
        .execute("UPDATE tmp_items SET label = 'z' WHERE id <= 2")
        .await?;
    assert_eq!(updated.columns, Vec::<String>::new());
    assert_eq!(updated.rows, Vec::<Vec<Option<String>>>::new());
    assert_eq!(updated.affected_rows, 2);
    Ok(())
}

#[tokio::test]
async fn returns_server_error_when_syntax_invalid() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let err = session.execute("SELEC 1").await;

    match err {
        Err(DbError::Server { code, message }) => {
            assert_eq!(code, 1064);
            assert_ne!(message, "");
        }
        other => panic!("expected DbError::Server(1064), got {other:?}"),
    }

    // Connection must stay usable after a server error.
    let followup = session.execute("SELECT 1 AS ok").await?;
    assert_eq!(followup.rows, vec![vec![Some("1".to_owned())]]);
    Ok(())
}

#[tokio::test]
async fn truncates_at_1000_rows() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let res = session.execute("SELECT id, n FROM big_table").await?;

    assert_eq!(res.rows.len(), MAX_ROWS);
    assert!(res.truncated);

    // Server-side sql_select_limit must not affect aggregations or INSERT ... SELECT.
    let count = session.execute("SELECT COUNT(*) FROM big_table").await?;
    assert_eq!(count.rows, vec![vec![Some("1500".to_owned())]]);
    Ok(())
}

#[tokio::test]
async fn does_not_truncate_at_exactly_1000() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let res = session
        .execute("SELECT id, n FROM big_table LIMIT 1000")
        .await?;

    assert_eq!(res.rows.len(), MAX_ROWS);
    assert!(!res.truncated);
    Ok(())
}

#[tokio::test]
async fn session_stays_usable_after_truncation() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let truncated = session.execute("SELECT id FROM big_table").await?;
    assert!(truncated.truncated);

    let next = session.execute("SELECT 42 AS answer").await?;
    assert_eq!(next.rows, vec![vec![Some("42".to_owned())]]);
    assert!(!next.truncated);
    Ok(())
}

#[tokio::test]
async fn keeps_database_between_executions() -> Result<(), DbError> {
    let mut cfg = common::test_config();
    cfg.database = None;
    let mut session = Session::connect(cfg).await?;

    session.execute("USE rsql_test").await?;
    let res = session.execute("SELECT DATABASE() AS db").await?;
    assert_eq!(res.rows, vec![vec![Some("rsql_test".to_owned())]]);
    Ok(())
}

#[tokio::test]
async fn rejects_multiple_statements() {
    let mut session = common::connect_test_session().await;
    let err = session.execute("SELECT 1; SELECT 2").await;
    assert!(matches!(err, Err(DbError::MultipleStatements)));
}

#[tokio::test]
async fn cancels_long_query() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let handle = session.cancel_handle();

    let started = Instant::now();
    let cancel_task = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        handle.cancel().await
    });

    let exec_res = session.execute("SELECT SLEEP(30)").await;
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

    // Session must remain usable after cancellation.
    let followup = session.execute("SELECT 1 AS alive").await?;
    assert_eq!(followup.rows, vec![vec![Some("1".to_owned())]]);
    Ok(())
}

#[tokio::test]
async fn cancels_long_query_returning_server_1317() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let handle = session.cancel_handle();

    let started = Instant::now();
    let cancel_task = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        handle.cancel().await
    });

    let exec_res = session.execute("SELECT SLEEP(30) FROM big_table").await;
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
async fn truncates_huge_cross_join_fast() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let started = Instant::now();
    // 1500 * 1500 = 2,250,000 rows; must stay fast via sql_select_limit + KILL QUERY fallback.
    let res = session
        .execute("SELECT a.id, b.id FROM big_table a CROSS JOIN big_table b")
        .await?;

    assert_eq!(res.rows.len(), MAX_ROWS);
    assert!(res.truncated);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "truncating large result took too long: {:?}",
        started.elapsed()
    );

    let followup = session.execute("SELECT 1 AS ok").await?;
    assert_eq!(followup.rows, vec![vec![Some("1".to_owned())]]);
    Ok(())
}

#[tokio::test]
async fn tls_required_accepts_valid_ca() -> Result<(), DbError> {
    let ca_path = common::test_ca_path();
    assert!(
        ca_path.exists(),
        "test CA not found at {}; run `./scripts/dev.ps1 up` first",
        ca_path.display()
    );

    let mut cfg = common::test_config();
    cfg.ssl = SslMode::Required;
    cfg.extra_root_cert = Some(ca_path);

    let mut session = Session::connect(cfg).await?;
    let res = session.execute("SHOW STATUS LIKE 'Ssl_cipher'").await?;
    assert_eq!(res.rows.len(), 1);
    let cipher = res.rows[0][1].as_deref().unwrap_or_default();
    assert!(!cipher.is_empty(), "expected active TLS cipher, got empty");
    Ok(())
}

#[tokio::test]
async fn tls_required_rejects_unknown_ca() {
    let mut cfg = common::test_config();
    cfg.ssl = SslMode::Required;
    cfg.extra_root_cert = None;

    let res = Session::connect(cfg).await;
    assert!(
        res.is_err(),
        "expected TLS connection with unknown self-signed CA to fail without fallback"
    );
}

#[tokio::test]
async fn error_messages_never_contain_password() {
    let secret = "UltraSecretWrongPass_987654321!";
    let mut cfg = common::test_config();
    cfg.password = SecretString::from(secret);

    let Err(err) = Session::connect(cfg).await else {
        panic!("expected authentication failure");
    };

    let display = err.to_string();
    let debug = format!("{err:?}");
    assert!(!display.contains(secret));
    assert!(!debug.contains(secret));
}
