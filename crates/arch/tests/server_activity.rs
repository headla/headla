//! Every statement that reads `pg_stat_activity` keeps to its own database (issue #1147), over the real tree and on planted text.
//! Closest existing test: `limiter_calls.rs`, which also looks for a call that lacks its guard; it reads the lines of named files, while
//! this rule reads whole string literals of every file (a statement goes over several lines), so it is a rule of its own.

use headla_arch::server_activity::server_wide_reads;
use headla_arch::source_scan::rust_sources;

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn every_read_of_the_servers_connections_names_its_own_database() {
    let sources = rust_sources();
    let read = |path: &str| sources.iter().any(|(p, _)| p == path);
    assert!(read("crates/db/tests/full_text_start.rs"));
    assert!(read("crates/check/src/steps/auth/renewal_race.rs"));
    assert_eq!(server_wide_reads(&sources), Vec::<String>::new());
}

#[test]
fn planted_reads_of_the_whole_server_are_found_and_the_others_pass() {
    let found = server_wide_reads(&[
        file(
            "crates/db/tests/a.rs",
            "// \"FROM pg_stat_activity\" in a comment\nlet q = '\"';\nlet a = \"SELECT 1 FROM pg_stat_activity\";\n\
             let b = \"SELECT 1 \\\n    FROM pg_stat_activity\\\n    WHERE datname = current_database()\";\n",
        ),
        // The guard of one statement does not cover the next one, and a raw string over lines is reported where it starts.
        file(
            "crates/check/src/b.rs",
            "const OWN: &str = \"SELECT datname = current_database()\";\nconst ALL: &str = r#\"SELECT \"pid\"\nFROM pg_stat_activity\"#;\n",
        ),
        file("crates/arch/src/c.rs", "const VIEW: &str = \"pg_stat_activity\";\n"),
    ]);
    let tail = "reads pg_stat_activity without `datname = current_database()`";
    assert_eq!(
        found,
        [
            format!("crates/db/tests/a.rs:3 {tail}"),
            format!("crates/check/src/b.rs:2 {tail}"),
        ]
    );
}
