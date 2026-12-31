//! The settings of the self-test program itself (issue #1785): it reads the database address and the demo password as the server does, from
//! the variable or from the file that its `_FILE` form names. A new file: the closest tests, in `shards.rs`, start the program for its
//! shards, and `crates/server/tests/secret_files.rs` starts the server.
#![cfg(unix)]

use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

/// The demo password that is only in a file.
const PASSWORD: &str = "only-in-a-file-5120";

/// The program, with no setting of the secrets that come from a file here.
fn program() -> Command {
    let mut program = Command::new(env!("CARGO_BIN_EXE_headla-check"));
    for name in ["DATABASE_URL", "HEADLA_DEMO_PASSWORD"] {
        program.env_remove(name).env_remove(format!("{name}_FILE"));
    }
    program
        .env_remove("HEADLA_CHECK_SHARD")
        .env_remove("HEADLA_BENCH_SUITE")
        .current_dir(headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .stdin(Stdio::null());
    program
}

/// A file of the tests with `text` in it, which only its owner may use.
fn file(name: &str, text: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, text).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    path
}

/// The server that is measured is a script here: it writes down its environment and ends, so the run fails and cleans up its database,
/// which is a port of this test.
#[test]
fn the_benchmark_takes_the_database_and_the_demo_password_from_their_files() {
    let database = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("postgres://me@{}/headla", database.local_addr().unwrap());
    let seen = file("bench-environment.txt", "");
    let server = file(
        "bench-server.sh",
        "#!/bin/sh\nenv > \"$HEADLA_TEST_SEEN\"\nexit 1\n",
    );
    let (tell, reached) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // Closed at once: the run must not wait for an answer.
        let _ = tell.send(database.accept().map(drop).is_ok());
    });
    let out = program()
        .args(["--bench".into(), file("bench-report.json", "")])
        .env("HEADLA_BENCH_BIN", server)
        .env("HEADLA_TEST_SEEN", &seen)
        .env("DATABASE_URL_FILE", file("bench-database", &address))
        .env(
            "HEADLA_DEMO_PASSWORD_FILE",
            file("bench-password", PASSWORD),
        )
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{said}");
    let reached = reached.recv_timeout(Duration::from_secs(10));
    assert_eq!(reached, Ok(true), "another database was used: {said}");
    let environment = std::fs::read_to_string(seen).unwrap();
    let lines: Vec<&str> = environment.lines().collect();
    let password = format!("HEADLA_DEMO_PASSWORD={PASSWORD}");
    assert!(
        lines.contains(&password.as_str()),
        "the server got another password"
    );
    // The server refuses a secret that is given twice.
    let twice = lines
        .iter()
        .find(|l| l.starts_with("HEADLA_DEMO_PASSWORD_FILE="));
    assert_eq!(twice, None);
}

#[test]
fn a_run_whose_secret_cannot_be_read_ends_at_once_and_names_the_variable() {
    let missing = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("no-such-password");
    assert!(!missing.exists());
    let report = file("refused-report.json", "");
    let report = report.to_str().unwrap();
    for mode in [
        &["--bench", report][..],
        &["--url", "http://127.0.0.1:1", "--self-test", report],
        &["--shards", "2", report],
    ] {
        let out = program()
            .args(mode)
            .env("HEADLA_DEMO_PASSWORD_FILE", &missing)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{mode:?}: {said}");
        let why = "HEADLA_DEMO_PASSWORD_FILE: the file it names cannot be read";
        assert!(said.starts_with(why), "{mode:?}: {said}");
    }
}
