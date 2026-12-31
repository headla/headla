//! `docs/security/operating.md` stays one complete list of what the operator does (issue #1511): each point says what Headla already
//! refuses or warns about and what it cannot see, and has a command that checks it.
//!
//! The closest test is `security_docs.rs`, which holds the other pages of that folder to the code; it is at 296 lines, so these checks
//! cannot be added there without passing the 300-line limit.

// Only `read` of the shared helpers is used here.
#[allow(dead_code)]
mod docs_common;

#[cfg(target_os = "linux")]
#[path = "operating_docs/commands.rs"]
mod commands;

use docs_common::read;

/// The numbered points of the page: the heading and the text up to the next heading of the same level.
fn points() -> Vec<(String, String)> {
    let page = read("docs/security/operating.md");
    page.split("\n## ")
        .skip(1)
        .filter(|part| part.starts_with(|c: char| c.is_ascii_digit()))
        .filter_map(|part| part.split_once('\n'))
        .map(|(heading, text)| (heading.to_string(), text.to_string()))
        .collect()
}

#[test]
fn the_page_has_every_point_of_the_list() {
    let headings: Vec<String> = points()
        .into_iter()
        .map(|(h, _)| h.to_lowercase())
        .collect();
    for point in [
        "certificate",
        "clock",
        "database account",
        "redis account",
        "server secret",
        "folder of the files",
        "log",
        "outgoing calls",
        "backup",
        "leaked passwords",
    ] {
        assert!(
            headings.iter().any(|h| h.contains(point)),
            "no point about the {point}: {headings:?}"
        );
    }
}

#[test]
fn every_point_says_what_headla_sees_and_has_a_command_that_checks_it() {
    let points = points();
    assert_eq!(points.len(), 10, "the ten points of the page");
    for (heading, text) in points {
        for part in ["**Headla itself:**", "**It cannot see:**", "**Check:**"] {
            assert!(text.contains(part), "{heading}: no {part}");
        }
        let check = text.split("**Check:**").nth(1).unwrap_or_default();
        assert!(
            check.contains("```sh\n"),
            "{heading}: the check has no command"
        );
    }
}

#[test]
fn the_last_step_of_the_install_page_is_this_page() {
    let install = read("docs/install.md");
    let server = install.split("\n## On a real server\n").nth(1);
    let server = server.expect("no part for a real server");
    let steps = server.split("\n## ").next().unwrap_or_default();
    let last = steps
        .lines()
        .rfind(|l| l.starts_with(|c: char| c.is_ascii_digit()))
        .unwrap_or_default();
    assert!(last.contains("](security/operating.md)"), "{last}");
}

/// The text of the point whose heading contains `name`.
fn point(name: &str) -> String {
    let found = points()
        .into_iter()
        .find(|(heading, _)| heading.to_lowercase().contains(name));
    found.map(|(_, text)| text).unwrap_or_default()
}

/// `/server/health` answers 200 when only Redis is down, so the page names the answer to look for (issue #1577).
/// Closest test: `every_point_says_what_headla_sees_and_has_a_command_that_checks_it`; it holds all points to one shape and knows no
/// answer of a command.
#[test]
fn the_redis_check_names_the_answers_of_the_health_route() {
    let text = point("redis account");
    let answers = read("crates/api/src/settings/dto.rs");
    assert!(answers.contains("\"down (reads go to Postgres)\""));
    for words in ["`checks.redis`", "`ok`", "`down (reads go to Postgres)`"] {
        assert!(text.contains(words), "the Redis check lacks {words}");
    }
}

/// A strict firewall that follows the table must not stop the lookup of names, the clock or the certificate (issue #1577).
/// Closest test: `the_page_has_every_point_of_the_list`; it reads the headings only.
#[test]
fn the_firewall_table_lets_out_names_time_and_the_certificate() {
    let text = point("outgoing calls");
    let rows: Vec<&str> = text.lines().filter(|l| l.starts_with("| ")).collect();
    for (what, port) in [
        ("(DNS)", "| 53, UDP and TCP |"),
        ("(NTP)", "| 123, UDP |"),
        ("certificate", "| 443 |"),
    ] {
        assert!(
            rows.iter().any(|r| r.contains(what) && r.ends_with(port)),
            "no row for {what} with {port}: {rows:#?}"
        );
    }
}

/// Headla reads the keyring file as the user `headla`, and only root may open `/etc/headla` (issue #1577).
/// Closest test: `every_variable_the_operating_page_names_is_one_the_configuration_reads` in `crates/arch/tests/env_table.rs`; it
/// compares names of variables and reads no value.
#[test]
fn the_keyring_file_of_the_examples_lies_where_headla_can_read_it() {
    let mut examples = 0;
    for page in ["docs/security/operating.md", "docs/connections.md"] {
        for after in read(page).split("HEADLA_KEYRING_FILE=/").skip(1) {
            examples += 1;
            assert!(
                after.starts_with("etc/headla-keys/"),
                "{page}: /{after:.40}"
            );
        }
    }
    assert!(examples >= 2, "an example on both pages: {examples}");
    let secret = point("server secret");
    assert!(secret.contains("install -d -m 750 -o root -g headla /etc/headla-keys"));
}
