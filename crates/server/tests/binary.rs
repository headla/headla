//! The real `headla` binary starts and answers its command line: `--help` prints the usage and exits 0, an unknown
//! option prints the usage on stderr and exits 2. A new file: the closest tests are the `parse` tests in
//! `src/cli.rs`, which check the parsed command but never run `main`, so they cannot see whether the binary acts on it.
//! The most items of an answer comes from the environment of the process (issue #1490).
//! What a started server prints and answers. How a process stops is in `stopping.rs`.

mod common;

use std::process::{Command, Output};

/// Run the built binary with `args`; no database or Redis is needed for these answers.
fn headla(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_headla"))
        .args(args)
        .output()
        .expect("the headla binary runs")
}

#[test]
fn help_prints_the_usage_and_exits_zero() {
    let out = headla(&["--help"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(stdout.contains("USAGE:"), "{stdout}");
    assert!(stdout.contains("headla db reset"), "{stdout}");
}

#[test]
fn an_unknown_option_prints_the_usage_and_exits_two() {
    let out = headla(&["--no-such-option"]);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "stderr: {stderr}");
    assert!(
        stderr.contains("Unknown option --no-such-option"),
        "{stderr}"
    );
    assert!(stderr.contains("USAGE:"), "{stderr}");
}

/// The check modes run the `headla-check` that lies beside the binary, with the same arguments, and say how to get it when there is none.
/// Closest test: `an_unknown_option_prints_the_usage_and_exits_two`; it runs the binary where the build put it, and there a real
/// `headla-check` may lie or not.
#[cfg(unix)]
#[test]
fn a_check_mode_runs_the_program_beside_the_binary_and_says_when_it_is_missing() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("check-beside");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    // A hard link: the system names a program by where a symbolic link points.
    let program = folder.join("headla");
    std::fs::hard_link(env!("CARGO_BIN_EXE_headla"), &program).expect("linked");
    let run = || {
        let mut check = Command::new(&program);
        let out = check.args(["--self-test", "a.json"]).output();
        out.expect("the headla binary runs")
    };
    let alone = run();
    let told = String::from_utf8_lossy(&alone.stderr);
    assert_eq!(alone.status.code(), Some(2), "{told}");
    assert!(told.contains("cargo build -p headla-check"), "{told}");

    std::os::unix::fs::symlink("/bin/echo", folder.join("headla-check")).expect("linked");
    let beside = run();
    assert_eq!(beside.status.code(), Some(0));
    assert_eq!(beside.stdout, b"--self-test a.json\n");
    let _ = std::fs::remove_dir_all(&folder);
}

/// Issue #1490. Closest test: `an_unknown_option_prints_the_usage_and_exits_two`, which gives the binary no environment of its own.
#[test]
fn a_largest_limit_that_is_no_number_of_items_stops_the_start() {
    let out = Command::new(env!("CARGO_BIN_EXE_headla"))
        .args(["serve", "--port", "0"])
        .env("HEADLA_MAX_LIMIT", "0")
        .output()
        .expect("the headla binary runs");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "{stderr}");
    assert!(stderr.contains("HEADLA_MAX_LIMIT"), "{stderr}");
}

/// What a start writes to stderr with `RUST_LOG` set to `filter` and the variables `more`. Nothing listens on port 1, so the start ends at
/// once with a security event.
fn log_of_a_failed_start(filter: &str, more: &[(&str, &std::path::Path)]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_headla"))
        .env("DATABASE_URL", "postgres://headla@127.0.0.1:1/headla")
        .env("RUST_LOG", filter)
        .envs(more.iter().copied())
        .output()
        .expect("the headla binary runs");
    assert_eq!(out.status.code(), Some(1));
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Issue #1380: the binary starts its log, with the filter of `RUST_LOG`. The closest test, `an_unknown_option_prints_the_usage_and_exits_two`,
/// ends before anything is logged, so it cannot be extended.
#[test]
fn the_log_is_written_and_rust_log_chooses_what_it_holds() {
    let all = log_of_a_failed_start("headla::security=info", &[]);
    assert!(all.contains("event=sys_connect_fail"), "{all}");
    let none = log_of_a_failed_start("off", &[]);
    assert!(!none.contains("event=sys_connect_fail"), "{none}");
}

/// Issue #1317: an address that is not one stops the start before any connection, with a message that names its variable and does not
/// repeat the value, which may hold a password. The closest test, `a_largest_limit_that_is_no_number_of_items_stops_the_start`, gives a
/// number and lets no start go on, so it cannot show that a right address is taken.
#[test]
fn a_wrong_address_stops_the_start_and_names_its_variable() {
    let names = ["HEADLA_PUBLIC_URL", "HEADLA_PWNED_URL"];
    for name in names {
        for bad in ["htt€p://x", "€€€", "https://u:S3CR3T@cms.example.com"] {
            let log = log_of_a_failed_start("headla::security=info", &[(name, bad.as_ref())]);
            assert!(log.contains(&format!("{name} ")), "{bad}: {log}");
            assert!(!log.contains("event=sys_connect_fail"), "{bad}: {log}");
            assert!(!log.contains("S3CR3T"), "{log}");
        }
    }
    // A right address (spaces around it do no harm) and an empty one let the start go on to the database.
    for good in [" https://cms.example.com/a ", " "] {
        let both = names.map(|name| (name, good.as_ref()));
        let log = log_of_a_failed_start("headla::security=info", &both);
        assert!(!names.iter().any(|n| log.contains(n)), "{good}: {log}");
        assert!(log.contains("event=sys_connect_fail"), "{good}: {log}");
    }
}

/// Issue #1497: a start names a folder of the files that other accounts of the machine can open, and says nothing of a private one. The
/// closest test, `the_log_is_written_and_rust_log_chooses_what_it_holds`, is about the filter of the log and runs on every system.
#[cfg(unix)]
#[test]
fn a_start_warns_of_a_folder_of_files_that_is_open_to_others() {
    use std::os::unix::fs::PermissionsExt;
    let id = std::process::id();
    let folder = std::env::temp_dir().join(format!("headla-open-folder-{id}"));
    std::fs::create_dir(&folder).expect("a new folder");
    let said = |mode| {
        let rights = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(&folder, rights).expect("its own folder");
        log_of_a_failed_start("off", &[("HEADLA_FILES_DIR", &folder)])
    };
    let (open, private) = (said(0o755), said(0o700));
    let _ = std::fs::remove_dir(&folder);
    let named = folder.to_string_lossy().into_owned();
    let warns = |log: &str| {
        log.lines()
            .any(|l| l.starts_with("warning: ") && l.contains(&named) && l.contains("(0755)"))
    };
    assert!(warns(&open), "{open}");
    assert!(!private.contains(&named), "{private}");
}

/// Issue #1503: every start of a server that other machines can reach says that its secret lies in its own database, and is quiet once
/// `HEADLA_SECRET` is set or on this machine only. A proxy it trusts means that others reach it, too (issue #1763). The closest
/// test, `a_start_warns_of_a_folder_of_files_that_is_open_to_others`, is about a folder and runs on Unix only.
#[test]
fn a_start_warns_of_a_secret_that_is_kept_in_the_database() {
    let warns = |args: &[&str], more: &[(&str, &str)]| {
        let out = Command::new(env!("CARGO_BIN_EXE_headla"))
            .args(args)
            .env("DATABASE_URL", "postgres://headla@127.0.0.1:1/headla")
            .env("HEADLA_ALLOW_PLAINTEXT", "listen")
            .env_remove("HEADLA_PUBLIC_URL")
            .env_remove("HEADLA_TRUSTED_PROXIES")
            .env_remove("HEADLA_KEYRING_FILE")
            .env_remove("HEADLA_SECRET_PREVIOUS")
            .env_remove("HEADLA_SECRET")
            .env_remove("HEADLA_SECRET_FILE")
            .envs(more.iter().copied())
            .output()
            .expect("the headla binary runs");
        let log = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(1), "{log}");
        assert!(
            log.contains("sys_connect_fail"),
            "the settings are fine: {log}"
        );
        log.lines()
            .any(|l| l.starts_with("warning: ") && l.contains("HEADLA_SECRET_PREVIOUS=project"))
    };
    let own = (
        "HEADLA_SECRET",
        "3f9a1c7e5b2d8046a1f3c9e7b5d2a8406c1e9f3a7b5d2c8e",
    );
    let address = ("HEADLA_PUBLIC_URL", "https://cms.example.com");
    let open = ["--host", "0.0.0.0"];
    assert!(warns(&open, &[]));
    assert!(warns(&[], &[address]), "behind a proxy on this machine");
    assert!(warns(&["worker"], &[address]));
    assert!(!warns(&open, &[own]));
    assert!(!warns(&[], &[own, address]));
    let here = ["--host", "127.0.0.1"];
    assert!(!warns(&here, &[]));
    let proxy = ("HEADLA_TRUSTED_PROXIES", "127.0.0.1");
    assert!(warns(&here, &[proxy]), "a trusted proxy, no public address");
    let file = std::env::temp_dir().join(format!("headla-own-secret-{}", std::process::id()));
    std::fs::write(&file, own.1).expect("its own file");
    let in_file = warns(
        &open,
        &[("HEADLA_SECRET_FILE", file.to_str().expect("a path"))],
    );
    let _ = std::fs::remove_file(&file);
    assert!(!in_file, "a secret that stands in a file is its own too");
}

/// What a started server says and answers. Windows has no SIGTERM to stop it with.
#[cfg(unix)]
mod started {
    use super::common::running::{files_of, free_port, Running};

    /// Issue #1490: the number in `HEADLA_MAX_LIMIT` is the one the routes hold. Closest test:
    /// `a_server_and_a_worker_stop_in_order_on_sigterm_as_on_ctrl_c` in `stopping.rs`, which runs on an empty project, where no route answers a list.
    #[tokio::test]
    async fn a_started_server_answers_at_most_as_many_items_as_its_environment_says() {
        headla_testkit::with_env(true, |env| async move {
            let port = free_port();
            let args = ["serve", "--port", &port.to_string(), "--no-workers"];
            let server = Running::start(&args, &env.schema, &[("HEADLA_MAX_LIMIT", "5")]);
            let fits = server.get(port, "/items/articles?limit=5&fields=id");
            assert!(fits.starts_with("HTTP/1.1 200"), "{fits}");
            let refused = server.get(port, "/items/articles?limit=6&fields=id");
            assert!(
                refused.starts_with("HTTP/1.1 400") && refused.contains("at most 5 items"),
                "{refused}"
            );
            drop(server);
            let _ = std::fs::remove_dir_all(files_of(&env.schema));
        })
        .await;
    }

    /// The password of a Redis account stands in `REDIS_URL` (docs/security/operating.md, issue #1511), and what the start prints ends in
    /// the log of the system. The closest test, `a_server_and_a_worker_stop_in_order_on_sigterm_as_on_ctrl_c` in `stopping.rs`, starts
    /// without a password.
    #[tokio::test]
    async fn a_start_prints_the_address_of_redis_without_its_password() {
        headla_testkit::with_env(false, |env| async move {
            // Nothing listens on port 1: Headla starts without a cache.
            let redis = "redis://headla:S3CR3T-sentinel@127.0.0.1:1";
            let args = ["serve", "--port", "0"];
            let running = Running::start(&args, &env.schema, &[("REDIS_URL", redis)]);
            let printed = running.stopped_by("-TERM").said.join("\n");
            let _ = std::fs::remove_dir_all(files_of(&env.schema));
            assert!(printed.contains("127.0.0.1:1"), "{printed}");
            // The person who started it learns that the cache is off.
            let off = "127.0.0.1:1 is not reachable; reading straight from PostgreSQL";
            assert!(printed.contains(off), "{printed}");
            assert!(!printed.contains("S3CR3T-sentinel"), "{printed}");
        })
        .await;
    }
}
