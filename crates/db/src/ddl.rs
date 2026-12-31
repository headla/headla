//! Statements sea-query can't build: schemas, databases, database roles,
//! privileges, row-level security policies and named constraints.
//!
//! Every name passed here is either a Headla constant or was checked with
//! `valid_identifier` (or comes from the PostgreSQL catalog), and is quoted by
//! [`ident`]. No value is ever written into these statements; values are bound.

use headla_core::model::MAX_KEY_LEN;
use sqlx::{AssertSqlSafe, PgConnection};

/// A quoted SQL identifier: `"name"`, with inner quotes doubled.
pub fn ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Are `a` and `b` one name for PostgreSQL? It keeps the first [`MAX_KEY_LEN`] characters of a name (issue #1925).
pub fn same_name(a: &str, b: &str) -> bool {
    a.chars().take(MAX_KEY_LEN).eq(b.chars().take(MAX_KEY_LEN))
}

/// Run one statement built here.
pub async fn run(conn: &mut PgConnection, statement: String) -> Result<(), sqlx::Error> {
    sqlx::query(AssertSqlSafe(statement))
        .execute(conn)
        .await
        .map(|_| ())
}

/// Run one statement built here on any pooled connection.
pub async fn run_on_pool(pool: &sqlx::PgPool, statement: String) -> Result<(), sqlx::Error> {
    sqlx::query(AssertSqlSafe(statement))
        .execute(pool)
        .await
        .map(|_| ())
}

pub fn create_schema(schema: &str) -> String {
    format!("CREATE SCHEMA IF NOT EXISTS {}", ident(schema))
}

pub fn drop_schema(schema: &str) -> String {
    format!("DROP SCHEMA IF EXISTS {} CASCADE", ident(schema))
}

pub fn drop_database(name: &str) -> String {
    format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", ident(name))
}

pub fn create_database(name: &str) -> String {
    format!("CREATE DATABASE {}", ident(name))
}

pub fn create_role(role: &str) -> String {
    format!("CREATE ROLE {} NOLOGIN NOINHERIT NOBYPASSRLS", ident(role))
}

/// `SET TRUE` is said, because a grant that says nothing leaves an earlier `SET FALSE` as it is (issue #1800).
pub fn grant_role_to_current_user(role: &str) -> String {
    format!("GRANT {} TO CURRENT_USER WITH SET TRUE", ident(role))
}

pub fn grant_schema_usage(schema: &str, roles: &[&str]) -> String {
    format!("GRANT USAGE ON SCHEMA {} TO {}", ident(schema), list(roles))
}

pub fn enable_rls(table: &str) -> String {
    format!("ALTER TABLE {} ENABLE ROW LEVEL SECURITY", ident(table))
}

pub fn grant_table(table: &str, roles: &[&str]) -> String {
    format!(
        "GRANT SELECT, INSERT, UPDATE, DELETE ON {} TO {}",
        ident(table),
        list(roles)
    )
}

pub fn grant_sequence(schema: &str, sequence: &str, roles: &[&str]) -> String {
    format!(
        "GRANT USAGE, SELECT ON SEQUENCE {}.{} TO {}",
        ident(schema),
        ident(sequence),
        list(roles)
    )
}

/// `LOCK TABLE` in the mode a change of its columns or policies takes: nothing reads or writes the table until the transaction ends.
pub fn lock_table(table: &str) -> String {
    format!("LOCK TABLE {} IN ACCESS EXCLUSIVE MODE", ident(table))
}

/// `LOCK TABLE` in the mode of a read: other reads and writes go on, a change of its columns waits until the transaction ends.
pub fn lock_columns(table: &str) -> String {
    format!("LOCK TABLE {} IN ACCESS SHARE MODE", ident(table))
}

pub fn drop_policy(name: &str, table: &str) -> String {
    format!("DROP POLICY IF EXISTS {} ON {}", ident(name), ident(table))
}

/// `CREATE POLICY`. `using` and `check` are conditions rendered by sea-query.
pub fn create_policy(
    name: &str,
    table: &str,
    permissive: bool,
    command: &str,
    roles: &[&str],
    using: Option<String>,
    check: Option<String>,
) -> String {
    let mut s = format!(
        "CREATE POLICY {} ON {} AS {} FOR {command} TO {}",
        ident(name),
        ident(table),
        if permissive {
            "PERMISSIVE"
        } else {
            "RESTRICTIVE"
        },
        list(roles)
    );
    if let Some(u) = using {
        s.push_str(&format!(" USING ({u})"));
    }
    if let Some(c) = check {
        s.push_str(&format!(" WITH CHECK ({c})"));
    }
    s
}

pub fn set_local_role(role: &str) -> String {
    format!("SET LOCAL ROLE {}", ident(role))
}

/// `ALTER TABLE … ADD UNIQUE`. PostgreSQL picks the name, one that fits and that nothing has: whoever needs the constraint later finds it
/// by its table and column (issue #1857).
pub fn add_unique(table: &str, column: &str) -> String {
    format!(
        "ALTER TABLE {} ADD UNIQUE ({})",
        ident(table),
        ident(column)
    )
}

/// `ALTER TABLE` that makes the binary float `columns` of `table` exact decimals, in one rewrite of the table. Each value goes through
/// its text: the shortest decimal that reads back the same, not the binary expansion.
pub fn floats_to_numeric(table: &str, columns: &[String]) -> String {
    let changes: Vec<String> = columns
        .iter()
        .map(|c| ident(c))
        .map(|c| format!("ALTER COLUMN {c} TYPE numeric USING {c}::text::numeric"))
        .collect();
    format!("ALTER TABLE {} {}", ident(table), changes.join(", "))
}

/// `CREATE INDEX` on columns of a table, in the order given. Each column is `NULLS FIRST`: Headla sorts ascending with the empty
/// values first and descending with them last, and that is the one order of an index that serves both directions (a backward scan).
pub fn create_index(name: &str, table: &str, columns: &[String]) -> String {
    create_index_of(name, table, columns, false)
}

/// `CREATE [UNIQUE] INDEX` on `columns` of `table`: a unique index keeps two rows from holding the same values in them.
pub fn create_index_of(name: &str, table: &str, columns: &[String], unique: bool) -> String {
    let columns: Vec<String> = columns
        .iter()
        .map(|c| format!("{} NULLS FIRST", ident(c)))
        .collect();
    format!(
        "CREATE {}INDEX {} ON {} ({})",
        if unique { "UNIQUE " } else { "" },
        ident(name),
        ident(table),
        columns.join(", ")
    )
}

pub fn drop_index(name: &str) -> String {
    format!("DROP INDEX IF EXISTS {}", ident(name))
}

pub fn rename_index(name: &str, new: &str) -> String {
    format!(
        "ALTER INDEX IF EXISTS {} RENAME TO {}",
        ident(name),
        ident(new)
    )
}

pub fn drop_constraint(table: &str, constraint: &str) -> String {
    format!(
        "ALTER TABLE {} DROP CONSTRAINT IF EXISTS {}",
        ident(table),
        ident(constraint)
    )
}

fn list(roles: &[&str]) -> String {
    roles
        .iter()
        .map(|r| ident(r))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_one_when_what_postgresql_keeps_of_them_is_the_same() {
        let (kept, cut) = ("a".repeat(63), "a".repeat(64));
        assert!(same_name(&cut, &kept) && same_name(&kept, &cut) && same_name("a", "a"));
        assert!(!same_name(&kept, &kept[1..]) && !same_name("a", "b"));
    }

    #[test]
    fn identifiers_are_quoted() {
        assert_eq!(ident("articles"), "\"articles\"");
        assert_eq!(ident("a\"b"), "\"a\"\"b\"");
        let read = "LOCK TABLE \"a\"\"b\" IN ACCESS SHARE MODE";
        assert_eq!(lock_columns("a\"b"), read);
        assert_eq!(
            create_policy("hp_select_1_0", "articles", true, "SELECT", &["headla_anon"], Some("TRUE".into()), None),
            "CREATE POLICY \"hp_select_1_0\" ON \"articles\" AS PERMISSIVE FOR SELECT TO \"headla_anon\" USING (TRUE)"
        );
    }
}
