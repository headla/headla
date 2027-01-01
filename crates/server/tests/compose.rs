//! The passwords and the `compose.yaml` of `docs/install.md`, carried out as they stand on the page (issue #1650; OWASP ASVS 5.0.0
//! V13.2.1): every service asks for a password, and Headla works with the Redis account the file gives it.
//!
//! No container runs here. The commands of the page write the two files, the command of the service `cache` starts a real
//! `redis-server` on a free port, and Headla gets the address of the file. The database is in `compose_database.rs`.
//!
//! A new file: the closest tests are those of `crates/core/tests/operating_docs/commands.rs`, which carry out the checks of the operating page; that crate can start no Headla.
#![cfg(unix)]

mod common;

use common::compose::{page, under, Files};
use common::send;
use common::wait::{seen, until_async};
use headla::{start, Config};
use headla_testroot::stand_in;
use serde_json::Value;
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// The program of Redis: `HEADLA_REDIS_SERVER`, which has to exist, or the one of the `PATH`; None when this machine has none.
fn redis_server() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("HEADLA_REDIS_SERVER").map(PathBuf::from) {
        assert!(
            named.exists(),
            "HEADLA_REDIS_SERVER is not there: {named:?}"
        );
        return Some(named);
    }
    let path = std::env::var_os("PATH")?;
    let mut programs = std::env::split_paths(&path).map(|dir| dir.join("redis-server"));
    programs.find(|program| program.exists())
}

/// The folder the page makes, with `.env` and `compose.yaml` in it, and the Redis of that file.
struct Installed {
    dir: PathBuf,
    files: Files,
    port: u16,
    redis: Option<Child>,
}

impl Installed {
    /// Carry out the block of the page that writes the two files. `sudo` is a stand-in, and the folder is a temporary one.
    fn new(server: &Path) -> Self {
        let dir = std::env::temp_dir().join(format!("headla-compose-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let free = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = free.local_addr().unwrap().port();
        // The image starts Redis on port 6379 with its data in /data; here both belong to the test.
        let own = format!("--port {port} --bind 127.0.0.1 --dir '{}'", dir.display());
        let line = format!("exec '{}' \"$@\" {own}", server.display());
        stand_in::program(&dir, "redis-server", &line).unwrap();
        let files = Files::written_in(&dir);
        let mut made = Self {
            dir,
            files,
            port,
            redis: None,
        };
        // The port is free from here on: Redis starts at once and needs it.
        drop(free);
        made.redis = Some(made.start_redis());
        made
    }

    /// Start the command of the service `cache` with its variables.
    fn start_redis(&self) -> Child {
        let cache = self.files.service("cache");
        let command = under(&cache, "command:");
        let script = command.strip_prefix("- sh\n- -c\n- |\n").unwrap();
        let script: Vec<&str> = script.lines().map(|l| l.trim_start()).collect();
        // Compose writes a dollar sign that is not its own as two.
        let mut shell = stand_in::shell(&self.dir, &script.join("\n").replace("$$", "$"));
        shell.envs(self.files.variables("cache"));
        shell.stdout(Stdio::null()).spawn().unwrap()
    }

    /// The address of Redis that the file gives to Headla, on the port of this test.
    fn redis_url(&self) -> String {
        let url = self.files.variable("headla", "REDIS_URL");
        assert!(url.ends_with("@cache:6379"), "{url}");
        url.replace("cache:6379", &format!("127.0.0.1:{}", self.port))
    }

    /// What Redis answers to `command`, asked with `before` (an address with an account, or nothing).
    fn asked(&self, before: &[&str], command: &[&str]) -> String {
        let port = self.port.to_string();
        let mut cli = Command::new("redis-cli");
        cli.args(["--no-auth-warning", "-p", &port]);
        let out = cli.args(before).args(command).output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        String::from_utf8_lossy(&text).trim().to_string()
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        if let Some(redis) = &mut self.redis {
            let _ = redis.kill();
            let _ = redis.wait();
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// What the health answer of a new Headla says about the Redis at `url`.
async fn health(url: &str) -> Value {
    let cfg = Config {
        redis_url: url.into(),
        ..Config::for_check(std::process::id(), "compose", true).unwrap()
    };
    let started = start(&cfg).await.unwrap_or_else(|e| panic!("{e}"));
    // A busy machine may answer later than the cache waits, so the answer is asked again for a while.
    let said = until_async(20, || async {
        let answer = send(
            &started.services,
            "GET",
            "/server/health",
            None,
            Value::Null,
        )
        .await;
        let redis = answer.body["checks"]["redis"].clone();
        let ok = redis == "ok";
        seen(redis, ok)
    })
    .await;
    started.discard().await;
    said
}

#[tokio::test]
async fn the_compose_file_gives_redis_a_password_that_headla_uses() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let Some(server) = redis_server() else {
        eprintln!("skipped: no redis-server on this machine (set HEADLA_REDIS_SERVER)");
        return;
    };
    let made = Installed::new(&server);
    let url = made.redis_url();
    let own = ["-u", url.as_str()];
    let up = until_async(20, || async {
        let answer = made.asked(&own, &["ping"]);
        let up = answer == "PONG";
        seen(answer, up)
    })
    .await;
    assert_eq!(up, "PONG", "the account of Headla");

    let stranger = made.asked(&[], &["ping"]);
    assert!(stranger.starts_with("NOAUTH"), "{stranger}");
    for command in [&["get", "other:key"][..], &["flushall"], &["acl", "list"]] {
        let refused = made.asked(&own, command);
        assert!(refused.starts_with("NOPERM"), "{command:?}: {refused}");
    }
    assert_eq!(health(&url).await, "ok");

    let password = made.files.variable("db", "DB_PASSWORD");
    let address = format!("postgres://headla:{password}@db:5432/headla");
    assert_eq!(made.files.variable("headla", "DATABASE_URL"), address);
}

/// Closest test: `the_compose_file_gives_redis_a_password_that_headla_uses`; it tries three commands and cannot see every right.
#[test]
fn the_compose_file_and_the_operating_page_give_redis_the_same_account() {
    let account = |name: &str| -> Vec<String> {
        let text = page(name);
        let rights = text.lines().filter_map(|l| l.split_once("user headla on "));
        let rights = rights.filter_map(|(_, r)| r.split_once(" ~"));
        rights.map(|(_, rights)| rights.to_string()).collect()
    };
    let operating = account("docs/security/operating.md");
    assert_eq!(operating.len(), 1, "{operating:?}");
    assert_eq!(account("docs/install.md"), operating);
}

/// Closest test: `the_compose_file_gives_redis_a_password_that_headla_uses`; it reads the file for a server, not the short one for a trial.
#[test]
fn the_file_for_a_trial_is_open_to_this_computer_only_and_names_the_same_image() {
    let install = page("docs/install.md");
    let (_, part) = install.split_once("\n## Try it with Docker\n").unwrap();
    let file = part.split("```yaml\n").nth(1).unwrap();
    let file = file.split("```").next().unwrap();
    let ports: Vec<&str> = file.lines().filter(|l| l.contains("ports:")).collect();
    assert_eq!(ports, ["    ports: [\"127.0.0.1:8800:8800\"]"]);

    let images = install.lines().filter(|l| l.contains("image: headla/"));
    let images: Vec<&str> = images.map(str::trim).collect();
    assert_eq!(images.len(), 2, "{images:?}");
    assert_eq!(images[0], images[1]);
    assert!(
        page("README.md").contains(file),
        "the README has another file"
    );
}
