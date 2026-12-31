//! The table of environment variables in `docs/install.md` names every variable the configuration reads and no other (issue #1380),
//! and `docs/security/operating.md` names no other either (issue #1511).
//!
//! A new file: the closest test, `the_crate_table_of_architecture_md_is_the_table_of_the_crate_rule` in `docs_agree.rs`, compares a
//! table with a list of names; here the names are read from the code first, and that reading needs planted cases of its own.

use headla_arch::docs::variables_of_install;
use headla_arch::env_table::{read_by_the_configuration, unmarked, variables_in, Read};
use headla_arch::source_scan::{root, rust_sources};
use std::collections::BTreeSet;
use std::fs;

/// A planted tree: the path and the text of each file.
fn tree(planted: &[(&str, &str)]) -> Vec<(String, String)> {
    let owned = planted.iter().map(|(p, t)| (p.to_string(), t.to_string()));
    owned.collect()
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().copied().map(String::from).collect()
}

fn page(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_default()
}

#[test]
fn the_table_of_the_install_page_names_every_variable_the_configuration_reads_and_no_other() {
    let Read { names, hidden, .. } = read_by_the_configuration(&rust_sources());
    assert!(
        hidden.is_empty(),
        "write the name in the call, or add the registry to env_table.rs:\n{}",
        hidden.join("\n")
    );
    // One of each way to read: `Config`, `vars/`, the two registries, the driver.
    for name in [
        "DATABASE_URL",
        "RUST_LOG",
        "HEADLA_LOG_EXPORT_FILE",
        "HEADLA_FILES_S3_BUCKET",
        "HEADLA_FILES_DRIVER",
    ] {
        assert!(names.contains(name), "{name} was not found in the code");
    }
    let table = variables_of_install(&page("docs/install.md"));
    let missing: Vec<_> = names.difference(&table).collect();
    let extra: Vec<_> = table.difference(&names).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "docs/install.md, \"Environment variables\": missing {missing:?}, read by no code {extra:?}"
    );
}

/// Issue #1502. The closest test, `the_table_of_the_install_page_names_every_variable_the_configuration_reads_and_no_other`, does not know
/// which variable is a secret.
#[test]
fn every_variable_that_is_named_like_a_secret_is_marked_and_the_connections_page_lists_its_file() {
    let read = read_by_the_configuration(&rust_sources());
    let unmarked = unmarked(&read);
    assert!(
        unmarked.is_empty(),
        "read these with `secret`, or declare them with the `secret` of the registry: {unmarked:?}"
    );
    // One of each way to mark: the configuration, the two registries.
    for name in [
        "DATABASE_URL",
        "HEADLA_FILES_S3_SECRET_KEY",
        "HEADLA_LOG_EXPORT_SECRET",
    ] {
        assert!(read.secrets.contains(name), "{name}: {:?}", read.secrets);
    }
    let listed = variables_in(&page("docs/connections.md"));
    let files = read.secrets.iter().map(|name| format!("{name}_FILE"));
    let missing: Vec<_> = files.filter(|name| !listed.contains(name)).collect();
    assert!(missing.is_empty(), "docs/connections.md lacks {missing:?}");
}

#[test]
fn a_planted_secret_is_found_with_its_file_and_an_unmarked_one_is_named() {
    let config = "fn f() {\n    let secret = |name: &str| secrets.read(name);\n    let a = secret(\"DATABASE_URL\");\n    let b = S { secret: my_secret(\"NOT_THIS\"), tls: var(\"HEADLA_TLS_KEY\") };\n    var(\"HEADLA_API_TOKEN\"); var(\"HEADLA_MONKEY_X\"); secret(NAME);\n}\n";
    let driver = "const A: &str = \"HEADLA_X_KEY\";\nconst V: &[Variable] = &[\n    secret(\n        A,\n        \"about\",\n    ),\n    variable(\"HEADLA_X_PASSWORD\", \"\"),\n];\npub const fn secret(name: &str) {}\n";
    let read = read_by_the_configuration(&tree(&[
        ("crates/server/src/config/mod.rs", config),
        ("crates/services/src/files/drivers/x.rs", driver),
    ]));
    assert_eq!(read.secrets, set(&["DATABASE_URL", "HEADLA_X_KEY"]));
    for name in ["DATABASE_URL_FILE", "HEADLA_X_KEY_FILE"] {
        assert!(read.names.contains(name), "{name}: {:?}", read.names);
    }
    assert_eq!(unmarked(&read), ["HEADLA_API_TOKEN", "HEADLA_X_PASSWORD"]);
    assert_eq!(
        read.hidden,
        ["crates/server/src/config/mod.rs: secret(NAME"]
    );
}

#[test]
fn the_readme_links_to_the_install_page() {
    assert!(page("README.md").contains("](docs/install.md)"));
}

/// Issue #1511. The closest test, `the_table_of_the_install_page_names_every_variable_the_configuration_reads_and_no_other`, compares a
/// whole table; this page names only some variables, in its text and in its commands. It may also name the passwords of the compose file,
/// which are in the `.env` that the install page makes (issue #1708).
#[test]
fn every_variable_the_operating_page_names_is_one_the_configuration_reads() {
    let mut read = read_by_the_configuration(&rust_sources()).names;
    let install = page("docs/install.md");
    let made = install.split("cat > .env <<ENV\n").nth(1);
    let made = made.and_then(|text| text.split("\nENV\n").next());
    let lines = made.expect("the page makes `.env`").lines();
    read.extend(
        lines
            .filter_map(|l| l.split_once('='))
            .map(|(n, _)| n.to_string()),
    );
    let named = variables_in(&page("docs/security/operating.md"));
    for name in ["DATABASE_URL", "REDIS_URL", "HEADLA_SECRET"] {
        assert!(named.contains(name), "the page does not name {name}");
    }
    let unknown: Vec<_> = named.difference(&read).collect();
    assert!(
        unknown.is_empty(),
        "docs/security/operating.md names what no code reads: {unknown:?}"
    );
}

#[test]
fn a_variable_is_found_in_text_in_a_command_and_beside_other_signs() {
    let text = "`HEADLA_A` and HEADLA_B_2=1,\n```sh\necho \"$HEADLA_C\" ${HEADLA_D} -e HEADLA_E=x\n```\nPORT, Not_ONE, lower_case, HEADLA_FILES_*, (HEADLA_A)";
    // A name that is cut short with a star is reported as it stands, so it cannot hide a name that is gone.
    assert_eq!(
        variables_in(text),
        set(&[
            "HEADLA_A",
            "HEADLA_B_2",
            "HEADLA_C",
            "HEADLA_D",
            "HEADLA_E",
            "HEADLA_FILES_"
        ])
    );
}

#[test]
fn a_planted_variable_is_found_in_the_configuration_and_in_a_registry_but_not_in_a_test_or_a_comment(
) {
    let read = read_by_the_configuration(&tree(&[
        (
            "crates/server/src/config/mod.rs",
            "use super::var;\npub(super) use vars::var;\nfn f() {\n    let var = vars::var;\n    let a = var(\"PORT\"); // var(\"IN_A_COMMENT\")\n    let b = var(\n        \"HEADLA_LONG\",\n    );\n    let variable = my_var(\"OTHER_CALL\");\n}\n#[cfg(test)]\nmod tests {\n    fn t() { var(\"IN_A_TEST\"); }\n}\n#[cfg(test)]\nmod more_tests;\n",
        ),
        ("crates/server/src/config/more_tests.rs", "fn t() { var(\"IN_A_TEST_FILE\"); }\n"),
        (
            "crates/server/src/config/vars/mod.rs",
            "pub(super) fn var(name: &str) -> Option<String> {\n    std::env::var(name).ok()\n}\n",
        ),
        (
            "crates/server/src/config/vars/files.rs",
            "fn g() { Settings::collect(var); StorageChoice::collect(var); }\n",
        ),
        (
            "crates/services/src/files/drivers/x.rs",
            "/// Not \"HEADLA_X_DOC\".\nconst A: &str = \"HEADLA_X_2\";\nconst B: &str = \"HEADLA_X_2 is not set\";\nconst C: &str = \"PUT\";\nconst D: &str = \"x_Y\";\nconst E: &str = \"2_X\";\ninclude!(concat!(env!(\"OUT_DIR\"), \"/x.rs\"));\n",
        ),
        ("crates/services/src/files/s3.rs", "const N: &str = \"NOT_A_DRIVER\";\n"),
    ]));
    assert_eq!(read.names, set(&["PORT", "HEADLA_LONG", "HEADLA_X_2"]));
    assert_eq!(read.hidden, Vec::<String>::new());
}

#[test]
fn a_planted_read_that_hides_its_name_is_found() {
    // Every line hides a name: the reader has another name, another function of `std::env` reads, or a registry is not known.
    let hidden = [
        "let a = var(NAME);",
        "Other::collect(var);",
        "MailSettings::collect(var);",
        "mail::Settings::collect(var);",
        "let c = std::env::var_os(\"C\");",
        "let d = var_os(\"D\");",
        "let e = e::vars_os();",
        "for x in env::vars() {}",
        "let read = vars::var;",
        "let again = var;",
        "pub const READ: fn(&str) -> Option<String> = vars::var;",
        "use super::var as short;",
    ];
    // In the file of the reader only `std::env::var(name)` may read any name.
    let beside_the_reader = [
        "let read = std::env::var;",
        "let f = std::env::var_os(name);",
        "let g = std::env::var(other);",
        "let h = var(name);",
    ];
    let (config, reader) = (
        "crates/server/src/config/mod.rs",
        "crates/server/src/config/vars/mod.rs",
    );
    let read = read_by_the_configuration(&tree(&[
        (config, &hidden.join("\n")),
        (reader, &beside_the_reader.join("\n")),
    ]));
    assert_eq!(read.names, set(&[]));
    let expected: Vec<String> = hidden
        .iter()
        .map(|line| format!("{config}: {line}"))
        .chain(beside_the_reader.map(|line| format!("{reader}: {line}")))
        .collect();
    assert_eq!(read.hidden, expected);
}

#[test]
fn the_table_is_read_from_the_first_column_of_its_section() {
    let text = "## Settings\n\n`NOT_IN_THE_TABLE`\n\n### Environment variables\n\n| Variable | What |\n|---|---|\n| `A_ONE` | not `B_TWO` |\n\n### Next\n\n| `C_THREE` | x |\n";
    assert_eq!(variables_of_install(text), set(&["A_ONE"]));
}
