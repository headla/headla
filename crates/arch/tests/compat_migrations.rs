//! Migrations only add (issue #241): the real migrations, and a planted migration for each way to break.

use headla_arch::compat::migrations::{
    destructive, marker, names_problems, problems, INITIAL, ONE_FILE,
};
use headla_arch::source_scan::{files, root};

fn file(name: &str, sql: &str) -> Vec<(String, String)> {
    vec![(name.to_string(), sql.to_string())]
}

fn said(sql: &str) -> Vec<String> {
    destructive(sql).into_iter().map(|d| d.what).collect()
}

#[test]
fn the_migrations_of_the_repository_only_add() {
    let all: Vec<(String, String)> = files("migrations", &["sql"]);
    assert!(!all.is_empty(), "the migrations were not found");
    // A new migration is a new file; only while `ONE_FILE` is true (before the first release, issue #420) is a second file refused.
    let names: Vec<String> = all.iter().map(|(p, _)| file_name(p).to_string()).collect();
    assert_eq!(names_problems(&names, ONE_FILE), Vec::<String>::new());
    if ONE_FILE {
        assert_eq!(names, vec![INITIAL.to_string()]);
    }
    let version = std::fs::read_to_string(root().join("release/version.txt")).unwrap_or_default();
    let now = workspace_version();
    assert_eq!(problems(&all, version.trim(), &now), Vec::<String>::new());
}

/// The name of a migration file without its folder: "0001_initial.sql" for "migrations/0001_initial.sql".
fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The version of the workspace.
fn workspace_version() -> String {
    let manifest = std::fs::read_to_string(root().join("Cargo.toml")).unwrap_or_default();
    headla_arch::compat::workspace_version(&manifest)
}

#[test]
fn adding_a_table_a_column_an_index_or_a_constraint_is_fine() {
    let sql = "CREATE TABLE a (id int);\nALTER TABLE a ADD COLUMN b text;\nCREATE INDEX i ON a (b);\n\
               ALTER TABLE a DROP CONSTRAINT old_check;\nALTER TABLE a ADD CONSTRAINT c CHECK (b <> '');\nDROP TRIGGER IF EXISTS t ON a;";
    assert!(said(sql).is_empty());
}

#[test]
fn dropping_or_renaming_a_table_or_a_column_is_found() {
    assert_eq!(
        said("DROP TABLE IF EXISTS headla_users;"),
        vec!["drops the table headla_users"]
    );
    assert_eq!(
        said("ALTER TABLE t DROP COLUMN IF EXISTS c, DROP COLUMN d;"),
        vec!["drops the column c of t", "drops the column d of t"]
    );
    assert_eq!(said("DROP SCHEMA s CASCADE;"), vec!["drops the schema s"]);
    assert_eq!(
        said("alter table \"t\" rename to u;"),
        vec!["renames the table t"]
    );
    assert_eq!(
        said("ALTER TABLE t RENAME COLUMN a TO b;"),
        vec!["renames the column a of t"]
    );
    assert_eq!(
        said("ALTER TABLE t ALTER COLUMN a TYPE bigint;"),
        vec!["changes the type of the column a"]
    );
    assert_eq!(
        said("ALTER TABLE t ALTER COLUMN a SET DATA TYPE text;"),
        vec!["changes the type of the column a"]
    );
}

#[test]
fn comments_strings_and_other_renames_are_not_statements() {
    let sql = "-- DROP TABLE x;\n/* ALTER TABLE t DROP COLUMN c; */\nINSERT INTO m VALUES ('drop table y');\n\
               ALTER INDEX i RENAME TO j;\nALTER TABLE t RENAME CONSTRAINT a TO b;\nALTER TABLE t ALTER COLUMN c SET NOT NULL;";
    assert!(said(sql).is_empty(), "{:?}", said(sql));
}

#[test]
fn a_rename_that_keeps_the_old_name_working_is_the_alias_period() {
    let table = "ALTER TABLE headla_old RENAME TO headla_new;\nCREATE VIEW headla_old AS SELECT * FROM headla_new;";
    assert!(problems(&file("0008.sql", table), "1.0.0", "1.1.0").is_empty());
    let column = "ALTER TABLE t RENAME COLUMN a TO b;\nALTER TABLE t ADD COLUMN a text GENERATED ALWAYS AS (b) STORED;";
    assert!(problems(&file("0008.sql", column), "1.0.0", "1.1.0").is_empty());
    let bare = "ALTER TABLE headla_old RENAME TO headla_new;";
    let list = problems(&file("0008.sql", bare), "1.0.0", "1.1.0");
    assert_eq!(list.len(), 1);
    assert!(list[0].starts_with("0008.sql renames the table headla_old"));
    let other_view = "ALTER TABLE a RENAME TO b;\nCREATE VIEW c AS SELECT 1;";
    assert_eq!(
        problems(&file("0008.sql", other_view), "1.0.0", "1.1.0").len(),
        1
    );
}

#[test]
fn a_drop_is_for_a_major_version_that_says_so_on_purpose() {
    let sql = "-- headla:breaking 2.0.0\nALTER TABLE t DROP COLUMN c;";
    assert_eq!(marker(sql).as_deref(), Some("2.0.0"));
    // Before the major version the Cargo version has not been raised, and a marker that is not after the release is no marker.
    assert_eq!(problems(&file("0009.sql", sql), "1.0.0", "1.9.0").len(), 1);
    assert!(problems(&file("0009.sql", sql), "1.0.0", "2.0.0").is_empty());
    let same = "-- headla:breaking 1.5.0\nDROP TABLE t;";
    assert_eq!(problems(&file("0009.sql", same), "1.0.0", "1.9.0").len(), 2);
    let none = "ALTER TABLE t DROP COLUMN c;";
    assert_eq!(problems(&file("0009.sql", none), "1.0.0", "2.0.0").len(), 1);
}

#[test]
fn a_migration_that_drops_a_column_fails_the_gate_with_its_name() {
    let list = problems(
        &file(
            "0042_cleanup.sql",
            "ALTER TABLE headla_users DROP COLUMN email;",
        ),
        "0.1.0",
        "0.1.0",
    );
    assert_eq!(list.len(), 1);
    assert!(list[0].starts_with("0042_cleanup.sql drops the column email of headla_users"));
}

// Closest existing test: `a_migration_that_drops_a_column_fails_the_gate_with_its_name` plants a file too, but its rule is
// about the SQL inside a file (`problems`), and its `list.len() == 1` must stay. The rule here is about the file names.
#[test]
fn a_second_migration_file_is_found_and_says_to_edit_the_initial_one() {
    let planted = vec!["0001_initial.sql".to_string(), "0002_more.sql".to_string()];
    // The rule before the first release, whatever `ONE_FILE` says today: the release switches it off (CONTRIBUTING.md).
    let list = names_problems(&planted, true);
    assert_eq!(list.len(), 1, "{list:?}");
    assert!(
        list[0].starts_with("migrations/0002_more.sql")
            && list[0].contains("edit migrations/0001_initial.sql"),
        "{list:?}"
    );
    assert!(names_problems(&["0001_initial.sql".to_string()], true).is_empty());
    // Until the first release a file named by its time is a second file too.
    let timed = vec![INITIAL.to_string(), "20261205173000_more.sql".to_string()];
    assert_eq!(names_problems(&timed, true).len(), 1);
    // After it (issue #297), a new migration is named by the time it was made, so two branches never pick the same name;
    // the files that have a number keep it.
    assert!(names_problems(&timed, false).is_empty());
    let list = names_problems(
        &[
            INITIAL.to_string(),
            "0002_more.sql".to_string(),
            "2026120517300_short.sql".to_string(),
            "20261305173000_month.sql".to_string(),
            "20260005173000_month_zero.sql".to_string(),
            "20261232173000_day.sql".to_string(),
            "20261200173000_day_zero.sql".to_string(),
            "20261205240000_hour.sql".to_string(),
            "20261205176000_minute.sql".to_string(),
            "20261205173060_second.sql".to_string(),
            "20261205173000_Upper.sql".to_string(),
            "20261205173000.sql".to_string(),
            "20261205173001_fine_2.sql".to_string(),
            "20261231235959_fine_last.sql".to_string(),
            "20260101000000_fine_first.sql".to_string(),
        ],
        false,
    );
    assert_eq!(list.len(), 11, "{list:?}");
    assert!(
        list.iter().all(|l| l.contains("20261205173000_name.sql")),
        "each says how to name it: {list:?}"
    );
    assert!(!list.iter().any(|l| l.contains("_fine_")), "{list:?}");
}

// Closest test: `a_migration_that_drops_a_column_fails_the_gate_with_its_name`. It plants one file that breaks by its SQL;
// two harmless files that share a number are a different case, and its name would no longer say what it checks.
#[test]
fn two_migrations_with_the_same_number_fail_the_gate_once() {
    let files = vec![
        (
            "migrations/0014_a.sql".to_string(),
            "CREATE TABLE a (id int);".to_string(),
        ),
        (
            "migrations/0014_b.sql".to_string(),
            "CREATE TABLE b (id int);".to_string(),
        ),
        (
            "migrations/0015_c.sql".to_string(),
            "CREATE TABLE c (id int);".to_string(),
        ),
    ];
    let list = problems(&files, "0.1.0", "0.1.0");
    assert_eq!(list.len(), 1, "{list:?}");
    assert!(
        list[0].starts_with("migration number 0014 is used twice"),
        "{list:?}"
    );
}
