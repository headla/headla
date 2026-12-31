//! Build-speed rule (issue #240) over the real workspace manifest, and shown on planted text: the dev profile writes line tables only
//! (a panic in a test still names its file and line), dependencies get no debug info, and the release profile sets no debug info.
//! Size rule (issue #451): the release binary leaves out its symbol table (`strip = "symbols"`), and the web admin is built for
//! size with the profile `crates/server/build.rs` names (`size_problems`).

use headla_arch::profile::{problems, section, size_problems};
use headla_arch::source_scan::root;

const GOOD: &str = "[profile.dev]\nopt-level = 1\ndebug = \"line-tables-only\"\nsplit-debuginfo = \"unpacked\"\n\n[profile.dev.package.\"*\"]\nopt-level = 2\ndebug = false\n";

#[test]
fn the_dev_profile_of_the_workspace_writes_line_tables_only() {
    let manifest = std::fs::read_to_string(root().join("Cargo.toml")).unwrap_or_default();
    assert_eq!(problems(&manifest), Vec::<String>::new());
    // Size rule (issue #451): the server binary leaves out its symbol table, and the admin is built for size with the
    // profile the build script names.
    let script = std::fs::read_to_string(root().join("crates/server/build.rs")).unwrap_or_default();
    assert_eq!(size_problems(&manifest, &script), Vec::<String>::new());
}

#[test]
fn full_debug_info_or_a_missing_setting_is_found() {
    assert_eq!(problems(GOOD), Vec::<String>::new());
    let full = GOOD.replace("debug = \"line-tables-only\"", "debug = true");
    assert_eq!(
        problems(&full),
        vec!["[profile.dev] needs debug = \"line-tables-only\" (it has true)"]
    );
    let deps = GOOD.replace("debug = false", "opt-level = 2");
    assert_eq!(
        problems(&deps),
        vec!["[profile.dev.package.\"*\"] needs debug = false (it has nothing)"]
    );
    assert_eq!(problems("").len(), 3, "no profile at all");
}

#[test]
fn a_profile_for_the_tests_and_a_changed_release_profile_are_held_to_the_rule() {
    let test = format!("{GOOD}\n[profile.test]\ndebug = true\nsplit-debuginfo = \"unpacked\"\n");
    assert_eq!(
        problems(&test),
        vec!["[profile.test] needs debug = \"line-tables-only\" (it has true)"]
    );
    let release = format!("{GOOD}\n[profile.release]\nlto = true\ndebug = 1\n");
    assert_eq!(
        problems(&release),
        vec!["[profile.release] must not set debug (it has 1)"]
    );
    let untouched = format!("{GOOD}\n[profile.release]\nlto = true\n");
    assert!(problems(&untouched).is_empty());
    // The size rule on planted text: a release profile that keeps its symbols, an admin profile built for speed, and a
    // build script that builds the admin with another profile are each found.
    let sized = format!("{GOOD}\n[profile.release]\nstrip = \"symbols\"\n\n[profile.admin-wasm]\ninherits = \"release\"\nopt-level = \"z\"\nlto = true\ncodegen-units = 1\nstrip = true\n");
    let script = "const ADMIN_PROFILE: &str = \"admin-wasm\";";
    assert!(size_problems(&sized, script).is_empty());
    assert_eq!(
        size_problems(&sized.replace("strip = \"symbols\"\n", ""), script),
        vec!["[profile.release] needs strip = \"symbols\" (it has nothing)"]
    );
    assert_eq!(
        size_problems(&sized.replace("opt-level = \"z\"", "opt-level = 3"), script),
        vec!["[profile.admin-wasm] needs opt-level = \"z\" (it has 3)"]
    );
    assert_eq!(
        size_problems(&sized, "\"--release\""),
        vec!["crates/server/build.rs must build the admin with the profile admin-wasm"]
    );
}

#[test]
fn a_section_is_read_up_to_the_next_header_and_comments_are_cut() {
    let text = "[a]\nx = 1 # one\n[b]\ny = \"two\"\n";
    assert_eq!(
        section(text, "a"),
        Some(vec![("x".to_string(), "1".to_string())])
    );
    assert_eq!(section(text, "c"), None);
}

/// The test binary runs itself with this variable set and panics on purpose; the parent reads the backtrace.
const PLANTED: &str = "HEADLA_PROFILE_PLANTED_PANIC";

#[test]
fn a_panic_in_a_test_still_names_its_file_and_line() {
    if std::env::var(PLANTED).is_ok() {
        panic!("planted panic to read its backtrace");
    }
    let Ok(exe) = std::env::current_exe() else {
        panic!("the test binary has no path");
    };
    let out = std::process::Command::new(exe)
        .args(["--exact", "a_panic_in_a_test_still_names_its_file_and_line"])
        .args(["--nocapture", "--test-threads=1"])
        .env(PLANTED, "1")
        .env("RUST_BACKTRACE", "1")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(text.contains("planted panic"), "{text}");
    let named = text
        .lines()
        .any(|l| l.contains("build_profile.rs:") && l.trim_start().starts_with("at "));
    assert!(
        named,
        "the backtrace names no file and line of the test:\n{text}"
    );
}
