//! Fixed native SQLite schema installation and literal-preserving admission.
use super::*;

const BASE_SCHEMA: &[&str] = &[
    include_str!("../sqlite-schema.sql"),
    semantics::SCHEMA,
    session::SCHEMA,
    private_archive::SCHEMA,
    improve::SCHEMA,
    improve::CATALOG_SCHEMA,
    skill::SCHEMA,
];
const DERIVED_SCHEMA: &str = include_str!("../derived-schema.sql");

pub(super) async fn schema_present(conn: &mut Connection) -> StorageResult<bool> {
    sqlite_db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='oc_workspaces')",
    )
    .fetch_one(conn)
    .await
    .map_err(sqlite_err)
}

pub(super) async fn exec_schema(conn: &mut Connection) -> StorageResult<()> {
    for schema in BASE_SCHEMA.iter().copied().chain([DERIVED_SCHEMA]) {
        sqlite_db::raw_sql(schema)
            .execute(&mut *conn)
            .await
            .map_err(sqlite_err)?;
    }
    Ok(())
}

pub(super) async fn admit_schema(conn: &mut Connection) -> StorageResult<bool> {
    // This selects the expected layout. The full comparison still rejects
    // partial installs and any other schema differences.
    let has_derived_schema = sqlite_db::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='oc_derived_policies')",
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(sqlite_err)?;
    check_conn(conn, has_derived_schema).await?;
    Ok(has_derived_schema)
}

pub(super) async fn check_conn(
    conn: &mut Connection,
    has_derived_schema: bool,
) -> StorageResult<()> {
    sqlite_db::check_format(conn, "authority")
        .await
        .map_err(sqlite_err)?;
    let mut schemas = BASE_SCHEMA.to_vec();
    if has_derived_schema {
        schemas.push(DERIVED_SCHEMA);
    }
    sqlite_db::verify_schema(conn, &schemas)
        .await
        .map_err(sqlite_err)
}
