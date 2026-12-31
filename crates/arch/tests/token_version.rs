//! No code works out a token version outside the one SQL raise (issue #741), over the real tree and on planted text. Closest
//! existing test: `superuser.rs`, which also finds a write of one column outside its allowed files; it holds the planted role
//! files of its own rule, and this rule reads arithmetic, not assignments, so it is a rule of its own.

use headla_arch::source_scan::rust_sources;
use headla_arch::token_version::{computed_versions, RAISE_FILE};

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

const RAISE: &str = "const RAISE: &str = \"UPDATE headla_users SET token_version = token_version + 1 WHERE id = ANY($1)\";\n";

#[test]
fn only_the_sql_raise_works_out_a_token_version() {
    assert_eq!(computed_versions(&rust_sources()), Vec::<String>::new());
}

#[test]
fn planted_versions_worked_out_in_rust_or_bound_into_sql_are_found() {
    let planted = vec![
        file(RAISE_FILE, RAISE),
        file(
            "crates/services/src/users/mod.rs",
            "u.token_version = old.token_version + 1;\nuser.token_version += 1;\nlet v = 1 + user.token_version;\n\
             if u.token_version == session.token_version {}\nuser.token_version = saved.version;\n\
             #[cfg(test)]\nfn helper(u: &mut User) {\n    u.token_version += 1;\n}\n",
        ),
        file(
            "crates/db/src/repositories/users/user.rs",
            "\"UPDATE headla_users SET token_version = GREATEST(token_version, $7)\"\n\
             \"SELECT token_version::int8 FROM headla_users\"\n// token_version + 1 in a comment\n",
        ),
        // An arrow right after the name (a signature's return type) works nothing out; one lower than the version does.
        file(
            "crates/services/src/auth/version.rs",
            "fn token_version -> i64 {\nlet older = user.token_version - 1;\n",
        ),
        // Integration tests set versions up by hand.
        file("crates/server/tests/renewal.rs", "users[0].token_version += 1;\n"),
    ];
    assert_eq!(
        computed_versions(&planted),
        vec![
            "crates/services/src/users/mod.rs:1 works out a token version",
            "crates/services/src/users/mod.rs:2 works out a token version",
            "crates/services/src/users/mod.rs:3 works out a token version",
            "crates/db/src/repositories/users/user.rs:1 works out a token version",
            "crates/services/src/auth/version.rs:2 works out a token version",
        ]
    );
}

#[test]
fn a_raise_file_that_is_gone_or_does_not_raise_in_sql_is_found() {
    let moved = vec![file(RAISE_FILE, "pub fn raise() {}\n")];
    assert_eq!(
        computed_versions(&moved),
        vec![format!("{RAISE_FILE}: no SQL raise")]
    );
    assert_eq!(
        computed_versions(&[]),
        vec![format!("{RAISE_FILE}: no SQL raise")]
    );
}
