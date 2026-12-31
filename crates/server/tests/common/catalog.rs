//! What the upgrade test reads of a database (issue #241): the catalogue of a schema (its columns and the rows of every table), and
//! a dump of the project of a release for `release/fixture.sql`.

use sqlx::{PgPool, Row};
use std::collections::BTreeMap;

/// What a schema holds: the columns of every table, and how many rows each table has.
#[derive(Debug, PartialEq, Eq)]
pub struct Catalog {
    pub columns: BTreeMap<String, Vec<(String, String)>>,
    pub rows: BTreeMap<String, i64>,
}

pub async fn catalog(pool: &PgPool, schema: &str) -> Catalog {
    let columns = sqlx::query(
        "SELECT table_name, column_name, data_type FROM information_schema.columns WHERE table_schema = $1 ORDER BY 1, 2",
    )
    .bind(schema)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let mut map: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for r in columns {
        let (t, c, d): (String, String, String) = (r.get(0), r.get(1), r.get(2));
        map.entry(t).or_default().push((c, d));
    }
    let mut rows = BTreeMap::new();
    for table in map.keys() {
        let sql = format!("SELECT count(*) FROM \"{schema}\".\"{table}\"");
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_one(pool)
            .await
            .unwrap_or(-1);
        rows.insert(table.clone(), n);
    }
    Catalog { columns: map, rows }
}

/// A dump of the schema `schema` (the schema is named [`RELEASE_SCHEMA`] in it), as statements that [`headla_testkit::load_dump`] runs:
/// no ownership, no privileges, one `INSERT` for each row, and the sign-ins, tokens and one-time codes left out.
pub async fn dump(schema: &str, pool: &PgPool) -> Result<String, String> {
    // The key of this throwaway project is not kept: a recognisable one stands in for it.
    let update =
        format!("UPDATE \"{schema}\".headla_settings SET secret = repeat('0123456789abcdef', 4)");
    sqlx::query(sqlx::AssertSqlSafe(update))
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    let program = std::env::var("PG_DUMP").unwrap_or_else(|_| "pg_dump".into());
    let mut command = std::process::Command::new(program);
    command.arg(headla_testkit::database_url()).args([
        "--schema",
        schema,
        "--no-owner",
        "--no-privileges",
        "--no-comments",
        "--inserts",
    ]);
    for table in [
        "headla_sessions",
        "headla_spent_tokens",
        "headla_one_time_tokens",
        "headla_devices",
        "headla_api_tokens",
        "headla_auth_flows",
    ] {
        command.arg(format!("--exclude-table-data={schema}.{table}"));
    }
    let out = command
        .output()
        .map_err(|e| format!("pg_dump could not run: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string());
    }
    let text = String::from_utf8_lossy(&out.stdout).replace(schema, headla_testkit::RELEASE_SCHEMA);
    // `\restrict` lines and the settings that only newer servers know are not statements this loader runs.
    let kept: Vec<&str> = text
        .lines()
        .filter(|l| !l.starts_with('\\') && !l.starts_with("SET transaction_timeout"))
        .collect();
    Ok(kept.join("\n") + "\n")
}
