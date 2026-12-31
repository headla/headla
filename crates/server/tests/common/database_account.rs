//! What a start of the `headla` program says about the account of `DATABASE_URL`.

use std::process::Command;

/// What a start on the database at `url` writes to stderr; it has to succeed.
pub fn said_by_a_start(url: &str) -> String {
    let (code, said) = a_start(url, &[]);
    assert_eq!(code, Some(0), "{said}");
    said
}

/// The exit code of a start on the database at `url` with the variables `more`, and what it writes to stderr. `secret rotate` starts
/// Headla as `serve` does, and ends by itself.
pub fn a_start(url: &str, more: &[(&str, &str)]) -> (Option<i32>, String) {
    let files = std::env::temp_dir().join(format!(
        "headla-account-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let out = Command::new(env!("CARGO_BIN_EXE_headla"))
        .args(["secret", "rotate"])
        .env("DATABASE_URL", url)
        .env_remove("DB_SCHEMA")
        .env_remove("RUST_LOG")
        // Nothing listens on port 1: Headla starts without a cache.
        .env("REDIS_URL", "redis://127.0.0.1:1")
        .env("HEADLA_ALLOW_PLAINTEXT", "postgres")
        .env("HEADLA_FILES_DIR", &files)
        .envs(more.iter().copied())
        .output()
        .expect("the headla binary runs");
    let _ = std::fs::remove_dir_all(&files);
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    (out.status.code(), said)
}

/// The lines of `said` about the account.
pub fn about_the_account(said: &str) -> Vec<&str> {
    let about = |l: &&str| l.contains("database account") || l.contains("sys_database_account");
    said.lines().filter(about).collect()
}
