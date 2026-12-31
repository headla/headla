//! Every write of a person's roles or second factor raises their token version in the same function (issue #747), over the
//! real tree and on planted text. Closest existing test: `superuser.rs`, which also reads the SQL of the repositories for
//! one kind of write; it looks for a flag being set anywhere, while this rule pairs each write with a raise in its function
//! and reads the migrations too, so it is a rule of its own.

use headla_arch::session_version::{
    stale_besides, stale_own_changes, unraised, unraised_besides, OwnChanges, OWN_CHANGES,
};
use headla_arch::source_scan::{files, rust_sources};

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

/// The list the exemption tests plant: the two entries the real list held before #781 emptied it.
const PLANTED: OwnChanges = &[
    (
        "crates/db/src/repositories/auth/two_factor.rs",
        "enable",
        "turned on by the person",
    ),
    (
        "crates/db/src/repositories/auth/two_factor.rs",
        "OFF",
        "turned off by the person",
    ),
];

fn tree() -> Vec<(String, String)> {
    let mut all = rust_sources();
    all.extend(files("migrations", &["sql"]));
    all
}

#[test]
fn every_write_of_roles_or_second_factor_raises_the_token_version() {
    assert_eq!(unraised(&tree()), Vec::<String>::new());
    assert_eq!(stale_own_changes(&tree()), Vec::<String>::new());
    // Over a file list with no writes, every entry of the list is stale (none while the list is empty, see below).
    let all: Vec<String> = OWN_CHANGES
        .iter()
        .map(|(p, n, _)| format!("{p} {n}"))
        .collect();
    assert_eq!(stale_own_changes(&[]), all);
    // A person's own change of a second factor raises their version too (#781): no write is let through.
    assert_eq!(OWN_CHANGES, &[] as &[(&str, &str, &str)]);
}

#[test]
fn the_scan_reads_every_known_writer() {
    let tree = tree();
    for path in [
        "crates/db/src/repositories/auth/setup.rs",
        "crates/db/src/repositories/auth/two_factor.rs",
        "crates/db/src/repositories/users/user.rs",
        "migrations/0001_initial.sql",
    ] {
        assert!(
            tree.iter().any(|(p, _)| p == path),
            "the scan does not read {path}, so a write there would pass"
        );
    }
}

#[test]
fn planted_writers_without_a_raise_are_found() {
    let found = unraised(&[
        // A statement run by a function that does not raise.
        file(
            "crates/db/src/repositories/access/join.rs",
            "const JOIN: &str = \"INSERT INTO headla_user_roles (user_id, role_id) VALUES ($1, $2)\";\n\
             async fn join(tx: &mut Tx) {\n    sqlx::query(JOIN).execute(tx).await;\n}\n",
        ),
        // The statement in the function itself, split over lines and in lower case; and a helper whose one caller
        // does not raise.
        file(
            "crates/db/src/repositories/users/drop.rs",
            "pub(crate) async fn leave(tx: &mut Tx) {\n    sqlx::query(\"delete from\n headla_user_roles where user_id = $1\");\n}\n\
             fn update_roles(tx: &mut Tx) {\n    sqlx::query(\"UPDATE headla_user_roles SET role_id = $2\");\n}\n\
             pub async fn save(tx: &mut Tx) {\n    update_roles(tx);\n}\n",
        ),
        // Two-factor turned off for someone else.
        file(
            "crates/db/src/repositories/auth/factor.rs",
            "async fn clear(&self) {\n    q(\"UPDATE headla_users SET totp_enabled = false WHERE id = $1\");\n}\n",
        ),
        // A migration: a statement and a DO block.
        file(
            "migrations/0001_initial.sql",
            "-- moved\nUPDATE headla_user_roles SET role_id = 'b';\nDO $$\nBEGIN\n    DELETE FROM headla_user_roles;\nEND $$;\n",
        ),
    ]);
    let tail = "writes a person's roles or second factor without raising their token version";
    let expected: Vec<String> = [
        "crates/db/src/repositories/access/join.rs:1 JOIN",
        "crates/db/src/repositories/users/drop.rs:1 leave",
        "crates/db/src/repositories/users/drop.rs:5 update_roles",
        "crates/db/src/repositories/auth/factor.rs:1 clear",
        "migrations/0001_initial.sql:2 sql",
        "migrations/0001_initial.sql:4 sql",
    ]
    .iter()
    .map(|w| format!("{w} {tail}"))
    .collect();
    assert_eq!(found, expected);
}

#[test]
fn writers_with_a_raise_a_new_person_or_a_test_gate_pass() {
    let found = unraised(&[
        // The raise in the statement, in the function that runs the statement, or a person made in the same function.
        file(
            "crates/db/src/repositories/auth/setup.rs",
            "const JOIN: &str = \"WITH j AS (INSERT INTO headla_user_roles VALUES ($1, $2) RETURNING user_id)\n\
             UPDATE headla_users SET token_version = token_version + 1 WHERE id IN (SELECT user_id FROM j)\";\n\
             const MOVE: &str = \"UPDATE headla_user_roles SET role_id = $2\";\n\
             async fn moved(tx: &mut Tx) {\n    q(MOVE);\n    q(\"UPDATE headla_users SET token_version = token_version + 1\");\n}\n\
             async fn complete(tx: &mut Tx) {\n    q(\"INSERT INTO headla_users (id) VALUES ($1)\");\n    \
             q(\"INSERT INTO headla_user_roles VALUES ($1, $2)\");\n}\n",
        ),
        // A helper whose every caller raises or makes the person.
        file(
            "crates/db/src/repositories/users/user.rs",
            "async fn set_roles(tx: &mut Tx) {\n    q(\"DELETE FROM headla_user_roles WHERE user_id = $1\");\n}\n\
             async fn insert(tx: &mut Tx) {\n    q(\"INSERT INTO headla_users (id) VALUES ($1)\");\n    set_roles(tx);\n}\n\
             async fn update(tx: &mut Tx) {\n    q(\"UPDATE headla_users SET token_version = GREATEST(token_version, $7)\");\n    \
             set_roles(tx);\n}\n",
        ),
        // A call of the one raise of `users/raise.rs` (#741) in the function that writes, or in every caller of the helper.
        file(
            "crates/db/src/repositories/access/roles.rs",
            "async fn delete(tx: &mut Tx) {\n    raise::raise(tx, &ids);\n    q(\"DELETE FROM headla_user_roles\");\n}\n\
             async fn join(conn: &mut PgConnection) {\n    q(\"INSERT INTO headla_user_roles VALUES ($1, $2)\");\n    \
             raise::raise_on(conn, &joined);\n}\n\
             async fn set_roles(tx: &mut Tx) {\n    q(\"UPDATE headla_user_roles SET role_id = $2\");\n}\n\
             async fn update(tx: &mut Tx) {\n    raise::apply(tx, id, raise);\n    set_roles(tx);\n}\n",
        ),
        // Reads, test code and the comments of a function are not writes.
        file(
            "crates/db/src/repositories/model/snapshot.rs",
            "const M: &str = \"SELECT to_jsonb(ur) FROM headla_user_roles ur\";\n\
             // DELETE FROM headla_user_roles is not run here\n#[cfg(test)]\nmod tests {\n    \
             fn t() { q(\"DELETE FROM headla_user_roles\"); }\n}\n",
        ),
        file("crates/server/tests/upgrade.rs", "q(\"DELETE FROM headla_user_roles\");\n"),
        file(
            "migrations/0001_initial.sql",
            "-- DELETE FROM headla_user_roles\nCREATE TABLE headla_user_roles (user_id text);\nDO $$\nBEGIN\n    \
             UPDATE headla_users SET token_version = token_version + 1;\n    UPDATE headla_user_roles SET role_id = 'b';\nEND $$;\n",
        ),
    ]);
    assert_eq!(found, Vec::<String>::new());
}

/// A file with a statement in `RAISE_X` that does not raise, and a function that raises and names it as `named`.
fn helper_named(path: &str, named: &str) -> (String, String) {
    let text = format!(
        "const RAISE_X: &str = \"DELETE FROM headla_user_roles\";\nasync fn b(tx: &mut Tx) {{\n    \
         q(\"UPDATE headla_users SET token_version = token_version + 1\");\n    {named};\n}}\n"
    );
    file(path, &text)
}

#[test]
fn a_helper_is_used_only_where_its_name_stands_as_a_whole_word() {
    let dir = "crates/db/src/repositories/access";
    let found = unraised(&[
        // A longer name around it: a word character after it, before it, a letter, a digit.
        helper_named(&format!("{dir}/after.rs"), "RAISE_X_MORE"),
        helper_named(&format!("{dir}/before.rs"), "_RAISE_X"),
        helper_named(&format!("{dir}/letter.rs"), "RAISE_XY"),
        helper_named(&format!("{dir}/digit.rs"), "RAISE_X2"),
        // The name standing alone is a use, and its one caller raises.
        helper_named(&format!("{dir}/alone.rs"), "q(RAISE_X)"),
    ]);
    let tail =
        "RAISE_X writes a person's roles or second factor without raising their token version";
    let expected: Vec<String> = ["after", "before", "letter", "digit"]
        .iter()
        .map(|f| format!("{dir}/{f}.rs:1 {tail}"))
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn an_own_change_passes_only_with_both_its_file_and_its_name() {
    let write = |name: &str| {
        format!("async fn {name}(&self) {{\n    q(\"UPDATE headla_users SET totp_enabled = true WHERE id = $1\");\n}}\n")
    };
    let found = unraised_besides(
        &[
            file(
                "crates/db/src/repositories/auth/two_factor.rs",
                &write("enable"),
            ),
            file(
                "crates/db/src/repositories/auth/two_factor_admin.rs",
                &write("enable"),
            ),
            file(
                "crates/db/src/repositories/auth/two_factor.rs",
                &write("reset"),
            ),
        ],
        PLANTED,
    );
    let tail = "writes a person's roles or second factor without raising their token version";
    assert_eq!(
        found,
        vec![
            format!("crates/db/src/repositories/auth/two_factor_admin.rs:1 enable {tail}"),
            format!("crates/db/src/repositories/auth/two_factor.rs:1 reset {tail}"),
        ]
    );
}

#[test]
fn only_sql_files_under_migrations_are_read_as_sql() {
    let write = "UPDATE headla_user_roles SET role_id = 'b';\n";
    let found = unraised(&[
        file("crates/db/queries/move.sql", write),
        file("migrations/README.md", write),
        file("migrations/0002_move.sql", write),
    ]);
    assert_eq!(
        found,
        vec![
            "migrations/0002_move.sql:1 sql writes a person's roles or second factor without raising their token version"
                .to_string()
        ]
    );
}

#[test]
fn an_own_change_that_names_no_write_any_more_is_stale() {
    let stale = stale_besides(
        &[file(
            "crates/db/src/repositories/auth/two_factor.rs",
            "async fn enable(&self) {\n    q(\"UPDATE headla_users SET totp_enabled = true WHERE id = $1\");\n}\n",
        )],
        PLANTED,
    );
    assert_eq!(
        stale,
        vec!["crates/db/src/repositories/auth/two_factor.rs OFF".to_string()]
    );
}
