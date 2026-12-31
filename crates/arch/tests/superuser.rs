//! No code path writes the superuser flag of a role outside the built-in role setup (issue #508), over the real tree and
//! on planted text. Closest existing test: `enums.rs`, which also finds a name written outside its folders; it holds the
//! removed enums of controls and formats, and this rule reads SQL and field values, so it is a rule of its own.

mod long_functions;

use headla_arch::source_scan::{root, rust_sources};
use headla_arch::superuser::writers;
use long_functions::long_tests;

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn only_the_built_in_role_setup_writes_the_superuser_flag() {
    assert_eq!(writers(&rust_sources()), Vec::<String>::new());
}

#[test]
fn the_scan_reads_the_role_repository_and_the_role_service() {
    let sources = rust_sources();
    for path in [
        "crates/db/src/repositories/access/roles.rs",
        "crates/services/src/access/mod.rs",
        "crates/services/src/system/seed/mod.rs",
    ] {
        assert!(
            sources.iter().any(|(p, _)| p == path),
            "the scan does not read {path}, so a write there would pass"
        );
    }
}

/// Planted files of the role repository, the role service and a handler: writes, a gated module and a request value.
fn planted_role_files() -> Vec<(String, String)> {
    vec![
        file(
            "crates/db/src/repositories/access/roles.rs",
            "const U: &str = \"UPDATE headla_roles SET is_superuser = $5 WHERE id = $1\";\n\
             const I: &str = \"INSERT INTO headla_roles (id, name, is_superuser) VALUES ($1, $2, $3)\";\n\
             const C: &str = \"ON CONFLICT (id) DO UPDATE SET name = excluded.is_superuser\";\n",
        ),
        file(
            "crates/services/src/access/mod.rs",
            "r.is_superuser = b;\nlet role = Role { is_superuser: true, ..x };\nRole { is_superuser: superuser }\n\
             #[cfg(test)]\nmod fakes;\nmod real;\n",
        ),
        // A module declared without the gate is production code.
        file("crates/services/src/access/real.rs", "r.is_superuser = b;\n"),
        // A request value copied in, and the field shorthand that takes a local of that name.
        file(
            "crates/api/src/access/handlers.rs",
            "Role { name, is_superuser: body.is_superuser }\nlet role = Role { is_superuser, ..x };\nRole { key, is_superuser }\n",
        ),
    ]
}

/// Planted files that join a field value over lines, follow a test-only helper, or end in the middle of a write.
fn planted_joined_files() -> Vec<(String, String)> {
    vec![
        // A write after a test-only helper, a field whose value rustfmt put on the next line, and a production file that is
        // named like a test helper but is not declared as a test module.
        file(
            "crates/services/src/users/mod.rs",
            "fn a() {}\n#[cfg(test)]\nfn helper() -> u8 {\n    1\n}\nfn b(r: &mut Role) { r.is_superuser = true; }\n\
             let role = Role {\n    is_superuser:\n        body.flag,\n};\nr.is_superuser =\n    given;\n\
             #[cfg(test)]\n#[path = \"users_tests.rs\"]\nmod tests;\n",
        ),
        // A write on the last line, with nothing after it to join.
        file("crates/services/src/users/lock.rs", "fn a() {}\nr.is_superuser =\n"),
        file("crates/services/src/access/support.rs", "r.is_superuser = b;\n"),
    ]
}

#[test]
fn planted_writes_are_found() {
    let mut planted = planted_role_files();
    planted.extend(planted_joined_files());
    let found = writers(&planted);
    assert_eq!(
        found,
        vec![
            "crates/db/src/repositories/access/roles.rs:1 writes the superuser flag",
            "crates/db/src/repositories/access/roles.rs:3 writes the superuser flag",
            "crates/db/src/repositories/access/roles.rs inserts a role with the superuser flag",
            "crates/services/src/access/mod.rs:1 writes the superuser flag",
            "crates/services/src/access/mod.rs:2 writes the superuser flag",
            "crates/services/src/access/mod.rs:3 writes the superuser flag",
            "crates/services/src/access/real.rs:1 writes the superuser flag",
            "crates/api/src/access/handlers.rs:1 writes the superuser flag",
            "crates/api/src/access/handlers.rs:2 writes the superuser flag",
            "crates/api/src/access/handlers.rs:3 writes the superuser flag",
            "crates/services/src/users/mod.rs:6 writes the superuser flag",
            "crates/services/src/users/mod.rs:8 writes the superuser flag",
            "crates/services/src/users/mod.rs:11 writes the superuser flag",
            "crates/services/src/users/lock.rs:2 writes the superuser flag",
            "crates/services/src/access/support.rs:1 writes the superuser flag",
        ]
    );
}

#[test]
fn reads_declarations_tests_and_the_setup_pass() {
    let found = writers(&[
        file(
            "crates/db/src/repositories/users/user.rs",
            "\"WHERE u.status = 'active' AND r.is_superuser\"\nif a.is_superuser == b {}\nSome(r) if r.is_superuser => {}\n",
        ),
        file(
            "crates/api/src/access/dto.rs",
            "pub is_superuser: bool,\nis_superuser: role.is_superuser,\nlet x = Role { is_superuser: false };\n\
             is_superuser: r.role.is_superuser,\n\"SELECT id, is_superuser, name FROM headla_roles\"\n\
             .any(|r| r.is_superuser)\n",
        ),
        file(
            "crates/access/src/decide.rs",
            "fn a() {}\n#[cfg(test)]\nmod tests { fn r() -> Role { Role { is_superuser: true } } }\n\
             #[cfg(test)]\nmod more {\n    #[test] fn t() {\n        let a = 1;\n    }\n    \
             fn r(r: &mut Role) { r.is_superuser = true; }\n}\n\
             let ok = check::is_superuser::of(r);\n",
        ),
        // A test-only module kept in a folder of its own (`#[path]` to a `mod.rs`): every file in that folder.
        file(
            "crates/services/src/auth/mod.rs",
            "#[cfg(test)]\n#[path = \"fakes/mod.rs\"]\nmod fakes;\n",
        ),
        file("crates/services/src/auth/fakes/people.rs", "r.is_superuser = true;\n"),
        // Test-only files are known by their declaration: a `#[cfg(test)]` module, with or without `#[path]`, and every
        // file under a test-only module's folder.
        file(
            "crates/services/src/users/mod.rs",
            "#[cfg(test)]\n#[path = \"users_tests.rs\"]\nmod tests;\n",
        ),
        file("crates/services/src/users/users_tests.rs", "r.is_superuser = true;\n"),
        file(
            "crates/services/src/auth/twofactor/mod.rs",
            "#[cfg(test)]\nmod support;\n",
        ),
        file("crates/services/src/auth/twofactor/support.rs", "r.is_superuser = true;\n"),
        file("crates/services/src/lib.rs", "#[cfg(test)]\nmod testing;\n"),
        file("crates/services/src/testing/people.rs", "r.is_superuser = true;\n"),
        file(
            "crates/db/src/repositories/auth/setup.rs",
            "\"INSERT INTO headla_roles (id, is_superuser) VALUES ($1, true)\"",
        ),
        file("crates/core/src/access/role.rs", "is_superuser: true,"),
    ]);
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn the_abilities_and_superuser_tests_stay_under_50_lines() {
    for path in [
        "crates/api/tests/abilities.rs",
        "crates/arch/tests/superuser.rs",
    ] {
        let text = std::fs::read_to_string(root().join(path)).unwrap_or_default();
        assert!(text.contains("fn "), "{path} was not read");
        assert_eq!(long_tests(&text), vec![], "{path}");
    }
}
