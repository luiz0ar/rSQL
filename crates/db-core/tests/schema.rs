mod common;

use db_core::{DbError, MAX_ROWS};

#[tokio::test]
async fn lists_databases_including_rsql_test() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let dbs = session.list_databases().await?;
    assert!(
        dbs.iter().any(|db| db == "rsql_test"),
        "expected rsql_test in {dbs:?}"
    );
    Ok(())
}

#[tokio::test]
async fn lists_tables_in_rsql_test() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let tables = session.list_tables("rsql_test").await?;
    let names: Vec<&str> = tables.iter().map(|t| t.name.as_str()).collect();
    assert!(names.contains(&"users"), "expected users in {names:?}");
    assert!(
        names.contains(&"big_table"),
        "expected big_table in {names:?}"
    );
    Ok(())
}

#[tokio::test]
async fn describes_users_table_columns_and_primary_key() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let details = session.describe_table("rsql_test", "users").await?;

    assert_eq!(details.database, "rsql_test");
    assert_eq!(details.table, "users");

    let col_names: Vec<&str> = details.columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(col_names, vec!["id", "name", "bio", "avatar"]);

    let id_col = &details.columns[0];
    assert_eq!(id_col.key, "PRI");
    assert!(!id_col.nullable);
    assert!(id_col.extra.contains("auto_increment"));

    let bio_col = &details.columns[2];
    assert!(bio_col.nullable);

    assert!(
        details
            .indexes
            .iter()
            .any(|idx| idx.name == "PRIMARY" && idx.unique && idx.columns == vec!["id"]),
        "expected PRIMARY index on id in {:?}",
        details.indexes
    );
    Ok(())
}

#[tokio::test]
async fn previews_table_respecting_1000_row_limit() -> Result<(), DbError> {
    let mut session = common::connect_test_session().await;
    let res = session.preview_table("rsql_test", "big_table").await?;
    assert_eq!(res.rows.len(), MAX_ROWS);
    assert!(res.truncated);
    Ok(())
}

#[tokio::test]
async fn rejects_preview_for_nonexistent_table() {
    let mut session = common::connect_test_session().await;
    let err = session
        .preview_table("rsql_test", "does_not_exist_xyz")
        .await;
    assert!(matches!(err, Err(DbError::Server { code: 1146, .. })));
}
