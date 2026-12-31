//! The two numbers of the unchanged gate (`.github/scripts/gate.py compare`): a changed, added or
//! removed migration fails, WASM growth of more than 2 % fails, a shrink passes. Each case runs the
//! script on measurement files written here.

use headla_arch::source_scan::root;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn measurement(migration: &str, wasm: u64) -> String {
    format!(
        "{{\"migrations\": {{\"0001_initial.sql\": \"{migration}\"}}, \"wasm_bytes\": {}, \"wasm_gzip_bytes\": {wasm}}}",
        wasm * 4
    )
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gate-{}-{name}", std::process::id()));
    assert!(fs::create_dir_all(&dir).is_ok());
    dir
}

/// Run `gate.py compare main branch [extra]`; the exit code and what it said.
fn compare(name: &str, main: &str, branch: &str, extra: &[&str]) -> (i32, String) {
    let dir = scratch(name);
    let (a, b) = (dir.join("main.json"), dir.join("branch.json"));
    assert!(fs::write(&a, main).is_ok() && fs::write(&b, branch).is_ok());
    let out = Command::new("python3")
        .arg("-I")
        .arg(root().join(".github/scripts/gate.py"))
        .args(["compare"])
        .arg(&a)
        .arg(&b)
        .args(extra)
        .output();
    let _ = fs::remove_dir_all(&dir);
    let out = out.unwrap_or_else(|e| panic!("python3 is needed for the gate script: {e}"));
    let text = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
    (out.status.code().unwrap_or(-1), text)
}

#[test]
fn equal_migrations_and_the_same_size_pass() {
    let m = measurement("aaa", 1_000_000);
    let (code, said) = compare("same", &m, &m, &[]);
    assert_eq!(code, 0, "{said}");
}

#[test]
fn a_changed_added_or_removed_migration_fails() {
    let main = measurement("aaa", 1_000_000);
    let (code, said) = compare("changed", &main, &measurement("bbb", 1_000_000), &[]);
    assert_eq!(code, 1);
    assert!(said.contains("0001_initial.sql changed"), "{said}");
    let extra = main.replace(
        "}, \"wasm_bytes\"",
        ", \"0002_more.sql\": \"ccc\"}, \"wasm_bytes\"",
    );
    let (code, said) = compare("added", &main, &extra, &[]);
    assert!(
        code == 1 && said.contains("0002_more.sql was added"),
        "{said}"
    );
    let (code, said) = compare("removed", &extra, &main, &[]);
    assert!(
        code == 1 && said.contains("0002_more.sql was removed"),
        "{said}"
    );
}

#[test]
fn wasm_growth_over_two_percent_fails_and_less_passes() {
    let main = measurement("aaa", 1_000_000);
    let (code, said) = compare("grew", &main, &measurement("aaa", 1_021_000), &[]);
    assert!(
        code == 1 && said.contains("admin WASM grew 2.10 %"),
        "{said}"
    );
    let (code, said) = compare("edge", &main, &measurement("aaa", 1_019_000), &[]);
    assert_eq!(code, 0, "{said}");
    let (code, said) = compare("shrank", &main, &measurement("aaa", 500_000), &[]);
    assert_eq!(code, 0, "{said}");
}

#[test]
fn the_limit_can_be_set_and_unreadable_files_are_exit_2() {
    let main = measurement("aaa", 1_000_000);
    let bigger = measurement("aaa", 1_030_000);
    assert_eq!(
        compare("limit-3", &main, &bigger, &["--max-wasm-growth", "3"]).0,
        0
    );
    assert_eq!(
        compare("limit-1", &main, &bigger, &["--max-wasm-growth", "1"]).0,
        1
    );
    assert_eq!(compare("broken", &main, "not json", &[]).0, 2);
}
