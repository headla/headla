//! `HEADLA_CHECK_RESTORE=<file>` (issue #241): the self-test runs on the project of the last release instead of a fresh demo. The file is
//! the dump `release/fixture.sql`; it is loaded into the schema of the run before the server starts, so the server's own start runs this
//! build's migrations on it, and every step then signs in and works on the upgraded project. The demo logins of the dump have the password
//! [`PASSWORD`], which the run takes unless `HEADLA_DEMO_PASSWORD` says another.

use headla::Config;
use sqlx::Connection;

/// The schema a dump of a release is written for: the run puts its own schema name in its place.
pub const RELEASE_SCHEMA: &str = "headla_release_fixture";

/// The password of the demo logins in `release/fixture.sql`.
pub const PASSWORD: &str = "fixture-key-alpha-7391";

/// The dump `text` for the schema `schema`; an error when it is not a dump of a release.
pub fn for_schema(text: &str, schema: &str) -> Result<String, String> {
    if !text.contains(&format!("CREATE SCHEMA {RELEASE_SCHEMA}")) {
        return Err(format!(
            "the file is not a dump of a release: it does not make the schema {RELEASE_SCHEMA}"
        ));
    }
    Ok(text.replace(RELEASE_SCHEMA, schema))
}

/// Load the dump in `path` into the schema of `cfg`.
pub async fn load(cfg: &Config, path: &str) -> Result<(), String> {
    let schema = cfg
        .pg_schema
        .clone()
        .ok_or("the run has no schema of its own")?;
    let text = std::fs::read_to_string(path).map_err(|e| format!("could not read {path}: {e}"))?;
    let sql = for_schema(&text, &schema)?;
    let mut conn = sqlx::PgConnection::connect(&cfg.database_url)
        .await
        .map_err(|e| format!("could not reach the database to load {path}: {e}"))?;
    let done = sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(&mut conn)
        .await;
    let _ = conn.close().await;
    done.map(|_| ())
        .map_err(|e| format!("could not load {path}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_schema_of_the_run_takes_the_place_of_the_schema_of_the_dump() {
        let dump =
            format!("CREATE SCHEMA {RELEASE_SCHEMA};\nCREATE TABLE {RELEASE_SCHEMA}.t (a int);\n");
        let text = for_schema(&dump, "headla_check_main_7").unwrap_or_default();
        assert_eq!(
            text,
            "CREATE SCHEMA headla_check_main_7;\nCREATE TABLE headla_check_main_7.t (a int);\n"
        );
    }

    #[test]
    fn a_file_that_is_not_a_dump_of_a_release_is_refused() {
        assert!(for_schema("SELECT 1;", "x").is_err());
    }
}
