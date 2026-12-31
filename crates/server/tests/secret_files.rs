//! The production binary with a secret in a file (issue #1502). A file of its own: `binary.rs`, where the closest test stands, is full.
#![cfg(unix)]

use sqlx::{AssertSqlSafe, Connection, PgConnection};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// What `command` said when it ended. One that goes on (a server that found another database) is stopped after three
/// minutes.
fn ended(command: &mut Command) -> Output {
    let command = command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("the headla binary runs");
    let start = Instant::now();
    while child.try_wait().expect("a child").is_none() {
        if start.elapsed() > Duration::from_secs(180) {
            child.kill().expect("a running child");
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    child.wait_with_output().expect("its output")
}

/// Issue #1502: a secret comes from the file its `_FILE` variable names, and both forms at once stop every command before it touches a
/// database. The closest test, `a_start_warns_of_a_folder_of_files_that_is_open_to_others`, names a folder and no secret.
#[test]
fn a_secret_in_a_file_is_used_and_two_forms_of_one_stop_every_command() {
    use std::os::unix::fs::PermissionsExt;
    let file = std::env::temp_dir().join(format!("headla-secret-file-{}", std::process::id()));
    // Nothing listens on port 1.
    let address = "postgres://headla:S3CR3T-sentinel@127.0.0.1:1/headla";
    std::fs::write(&file, format!("{address}\n")).expect("a new file");
    let run = |mode, args: &[&str], direct: Option<&str>| {
        let rights = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(&file, rights).expect("its own file");
        let mut command = Command::new(env!("CARGO_BIN_EXE_headla"));
        command.args(args).env("HEADLA_DEV", "1");
        command
            .env_remove("DATABASE_URL")
            .envs(direct.map(|d| ("DATABASE_URL", d)));
        let out = ended(command.env("DATABASE_URL_FILE", &file));
        let said = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
        assert_eq!(out.status.code(), Some(1), "{said}");
        assert!(!said.contains("S3CR3T-sentinel"), "{said}");
        said
    };
    let (open, private) = (run(0o644, &["worker"], None), run(0o600, &["worker"], None));
    let twice: Vec<String> = [
        &["serve", "--port", "0"][..],
        &["worker"],
        &["db", "reset"],
        &["secret", "rotate"],
    ]
    .map(|args| run(0o600, args, Some(address)))
    .into();
    let _ = std::fs::remove_file(&file);
    let named = file.to_string_lossy().into_owned();
    let warns = |said: &str| {
        said.lines()
            .any(|l| l.starts_with("warning: ") && l.contains(&named))
    };
    for said in [&open, &private] {
        assert!(
            said.contains("event=sys_connect_fail"),
            "the address of the file is used: {said}"
        );
    }
    assert!(warns(&open) && open.contains("DATABASE_URL_FILE"), "{open}");
    assert!(!warns(&private), "{private}");
    for said in twice {
        assert!(
            said.contains("DATABASE_URL and DATABASE_URL_FILE"),
            "{said}"
        );
        assert!(!said.contains("sys_connect_fail"), "{said}");
    }
}

/// Issue #1502: the reset works on the database that the file names, with demo content only when `--demo` asks for it. The closest test,
/// `a_secret_in_a_file_is_used_and_two_forms_of_one_stop_every_command`, has no database.
#[tokio::test]
async fn a_reset_makes_the_database_of_the_file_new() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let name = headla_testkit::unique_schema();
    let base = headla_testkit::database_url();
    let (server, _) = base.rsplit_once('/').expect("the name of a database");
    let dir = std::env::temp_dir().join(&name);
    std::fs::create_dir_all(&dir).expect("a new folder");
    let file = dir.join("address");
    std::fs::write(&file, format!("{server}/{name}\n")).expect("a new file");
    let reset = |more: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_headla"));
        command.args(["db", "reset"]).args(more);
        // The cache keys of this test are its own too.
        command.env("HEADLA_DEV", "1").env("DB_SCHEMA", &name);
        command.env_remove("HEADLA_DEMO").env_remove("DATABASE_URL");
        command.env("HEADLA_FILES_DIR", dir.join("files"));
        let out = ended(command.env("DATABASE_URL_FILE", &file));
        let said = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
        (out.status.code(), said)
    };
    let (demo, empty) = (reset(&["--demo"]), reset(&[]));
    let _ = std::fs::remove_dir_all(&dir);
    let admin = PgConnection::connect(&format!("{server}/postgres")).await;
    let mut admin = admin.expect("the database of the server");
    let drop = format!("DROP DATABASE IF EXISTS \"{name}\" WITH (FORCE)");
    let dropped = sqlx::query(AssertSqlSafe(drop)).execute(&mut admin).await;
    dropped.expect("the database of this test");
    for ((code, said), content) in [
        (demo, "with fresh demo content"),
        (empty, "empty: open /admin"),
    ] {
        assert_eq!(code, Some(0), "{said}");
        let made = format!("Database \"{name}\" was dropped and created again, {content}");
        assert!(said.contains(&made), "{said}");
    }
}
