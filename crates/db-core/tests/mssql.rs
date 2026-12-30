use std::time::{Duration, Instant};

use db_core::{ConnectionConfig, DatabaseEngine, DbError, MAX_ROWS, Session, SslMode};
use secrecy::SecretString;
use tokio::sync::OnceCell;

static SEEDED: OnceCell<()> = OnceCell::const_new();

fn mssql_test_config(database: Option<&str>) -> ConnectionConfig {
    let port = std::env::var("MSSQL_PORT")
        .ok()
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(1434);
    let password =
        std::env::var("MSSQL_SA_PASSWORD").unwrap_or_else(|_| "Rsql_Pass123!".to_owned());

    ConnectionConfig {
        engine: DatabaseEngine::Mssql,
        host: "localhost".to_owned(),
        port,
        user: "sa".to_owned(),
        password: SecretString::from(password),
        database: database.map(str::to_owned),
        ssl: SslMode::Disabled,
        extra_root_cert: None,
    }
}

async fn ensure_seeded() {
    SEEDED
        .get_or_init(|| async {
            let mut master = match Session::connect(mssql_test_config(Some("master"))).await {
                Ok(s) => s,
                Err(err) => panic!(
                    "cannot connect to test SQL Server on localhost:1434 (start it with `./scripts/dev.ps1 up`): {err}"
                ),
            };

            if let Err(err) = master
                .execute("IF DB_ID(N'rsql_test') IS NULL CREATE DATABASE [rsql_test]")
                .await
            {
                panic!("failed to create rsql_test database: {err}");
            }

            let mut db = match Session::connect(mssql_test_config(Some("rsql_test"))).await {
                Ok(s) => s,
                Err(err) => panic!("failed to connect to rsql_test database: {err}"),
            };

            let create_users = "IF OBJECT_ID(N'dbo.users', N'U') IS NULL \
                CREATE TABLE dbo.users ( \
                    id INT IDENTITY(1,1) PRIMARY KEY, \
                    name NVARCHAR(100) NOT NULL, \
                    bio NVARCHAR(MAX) NULL, \
                    avatar VARBINARY(32) NULL \
                )";
            if let Err(err) = db.execute(create_users).await {
                panic!("failed to create dbo.users: {err}");
            }

            let seed_users = "IF NOT EXISTS (SELECT 1 FROM dbo.users) \
                INSERT INTO dbo.users (name, bio, avatar) VALUES \
                    (N'Ana', N'Engineer', 0xDEADBEEF), \
                    (N'Bruno', NULL, NULL), \
                    (N'', N'', 0x)";
            if let Err(err) = db.execute(seed_users).await {
                panic!("failed to seed dbo.users: {err}");
            }

            let create_big = "IF OBJECT_ID(N'dbo.big_table', N'U') IS NULL \
                CREATE TABLE dbo.big_table (id INT PRIMARY KEY, n INT NOT NULL)";
            if let Err(err) = db.execute(create_big).await {
                panic!("failed to create dbo.big_table: {err}");
            }

            let seed_big = "IF NOT EXISTS (SELECT 1 FROM dbo.big_table) \
                WITH seq AS ( \
                    SELECT 1 AS n \
                    UNION ALL \
                    SELECT n + 1 FROM seq WHERE n < 1500 \
                ) \
                INSERT INTO dbo.big_table (id, n) \
                SELECT n, n FROM seq \
                OPTION (MAXRECURSION 2000)";
            if let Err(err) = db.execute(seed_big).await {
                panic!("failed to seed dbo.big_table: {err}");
            }
        })
        .await;
}

async fn connect_mssql_session() -> Session {
    ensure_seeded().await;
    match Session::connect(mssql_test_config(Some("rsql_test"))).await {
        Ok(session) => session,
        Err(err) => panic!("cannot connect to rsql_test on SQL Server: {err}"),
    }
}

#[tokio::test]
async fn mssql_returns_rows_when_select() -> Result<(), DbError> {
    let mut session = connect_mssql_session().await;
    let res = session
        .execute("SELECT id, name FROM dbo.users ORDER BY id")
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
async fn mssql_distinguishes_null_from_empty() -> Result<(), DbError> {
    let mut session = connect_mssql_session().await;
    let null_res = session
        .execute("SELECT bio FROM dbo.users WHERE id = 2")
        .await?;
    assert_eq!(null_res.rows, vec![vec![None]]);

    let empty_res = session
        .execute("SELECT name, bio FROM dbo.users WHERE id = 3")
        .await?;
    assert_eq!(
        empty_res.rows,
        vec![vec![Some(String::new()), Some(String::new())]]
    );
    Ok(())
}

#[tokio::test]
async fn mssql_renders_varbinary_as_uppercase_hex() -> Result<(), DbError> {
    let mut session = connect_mssql_session().await;
    let res = session
        .execute("SELECT avatar FROM dbo.users WHERE id = 1")
        .await?;

    assert_eq!(res.columns, vec!["avatar"]);
    assert_eq!(res.rows, vec![vec![Some("0xDEADBEEF".to_owned())]]);
    Ok(())
}

#[tokio::test]
async fn mssql_reports_affected_rows_when_update() -> Result<(), DbError> {
    let mut session = connect_mssql_session().await;
    session
        .execute("CREATE TABLE #tmp_items (id INT PRIMARY KEY, label NVARCHAR(32))")
        .await?;
    let inserted = session
        .execute("INSERT INTO #tmp_items (id, label) VALUES (1, N'a'), (2, N'b')")
        .await?;
    assert_eq!(inserted.columns, Vec::<String>::new());
    assert_eq!(inserted.affected_rows, 2);

    let updated = session
        .execute("UPDATE #tmp_items SET label = N'z' WHERE id <= 2")
        .await?;
    assert_eq!(updated.columns, Vec::<String>::new());
    assert_eq!(updated.affected_rows, 2);
    Ok(())
}

#[tokio::test]
async fn mssql_returns_server_error_and_stays_usable() -> Result<(), DbError> {
    let mut session = connect_mssql_session().await;
    let err = session.execute("SELECT FROM").await;

    match err {
        Err(DbError::MssqlServer { number, message }) => {
            assert_eq!(number, 156);
            assert_ne!(message, "");
        }
        other => panic!("expected DbError::MssqlServer(156), got {other:?}"),
    }

    let followup = session.execute("SELECT 1 AS ok").await?;
    assert_eq!(followup.rows, vec![vec![Some("1".to_owned())]]);
    Ok(())
}

#[tokio::test]
async fn mssql_truncates_at_1000_rows_and_stays_usable() -> Result<(), DbError> {
    let mut session = connect_mssql_session().await;
    let res = session.execute("SELECT id, n FROM dbo.big_table").await?;

    assert_eq!(res.rows.len(), MAX_ROWS);
    assert!(res.truncated);

    let next = session.execute("SELECT 42 AS answer").await?;
    assert_eq!(next.rows, vec![vec![Some("42".to_owned())]]);
    assert!(!next.truncated);
    Ok(())
}

#[tokio::test]
async fn mssql_cancels_long_query() -> Result<(), DbError> {
    let mut session = connect_mssql_session().await;
    let handle = session.cancel_handle();

    let started = Instant::now();
    let cancel_task = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        handle.cancel().await
    });

    let exec_res = session.execute("WAITFOR DELAY '00:00:30'").await;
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

    // Must never silently reconnect after cancellation (would hide lost transactions/#temp tables).
    let followup = session.execute("SELECT 1 AS alive").await;
    assert!(
        matches!(followup, Err(DbError::Connection(ref msg)) if msg.contains("closed after cancellation")),
        "expected explicit session-closed error after cancel, got {followup:?}"
    );
    Ok(())
}

#[tokio::test]
async fn mssql_lists_schemas_tables_and_describes_users() -> Result<(), DbError> {
    let mut session = connect_mssql_session().await;

    let schemas = session.list_databases().await?;
    assert!(
        schemas.iter().any(|s| s == "dbo"),
        "expected dbo in {schemas:?}"
    );

    let tables = session.list_tables("dbo").await?;
    let names: Vec<&str> = tables.iter().map(|t| t.name.as_str()).collect();
    assert!(names.contains(&"users"), "expected users in {names:?}");
    assert!(
        names.contains(&"big_table"),
        "expected big_table in {names:?}"
    );

    let details = session.describe_table("dbo", "users").await?;
    assert_eq!(details.database, "dbo");
    assert_eq!(details.table, "users");
    let col_names: Vec<&str> = details.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(col_names, vec!["id", "name", "bio", "avatar"]);
    assert_eq!(details.columns[0].key, "PRI");
    assert!(!details.columns[0].nullable);
    assert_eq!(details.columns[0].extra, "identity");
    assert!(details.columns[2].nullable);
    assert!(
        details
            .indexes
            .iter()
            .any(|idx| idx.unique && idx.columns == vec!["id"]),
        "expected unique PK index on id in {:?}",
        details.indexes
    );

    let preview = session.preview_table("dbo", "big_table").await?;
    assert_eq!(preview.rows.len(), MAX_ROWS);
    assert!(preview.truncated);

    let missing = session.preview_table("dbo", "does_not_exist_xyz").await;
    assert!(matches!(
        missing,
        Err(DbError::MssqlServer { number: 208, .. })
    ));
    Ok(())
}
