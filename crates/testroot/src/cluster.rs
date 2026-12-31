//! A PostgreSQL server of a test's own, for what the shared server of `DATABASE_URL` cannot show: roles belong to the whole server, and
//! its settings do too. It is made with PostgreSQL's own programs in one temporary folder, runs on a free port at low priority, and is
//! stopped and removed when dropped.

mod programs;

use programs::{log_text, usable_programs};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Run a command to the end; its error output when it fails.
pub fn run(cmd: &mut Command) -> Result<(), String> {
    let out = cmd
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{cmd:?}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("{cmd:?}: {}", String::from_utf8_lossy(&out.stderr)))
    }
}

/// How often a server is started when it does not come up: another program can take the port between the choice and the start.
const TRIES: usize = 3;

/// How many of the last lines of PostgreSQL's log an error shows.
const LOG_LINES: usize = 20;

/// A free local port.
fn free_port() -> Result<u16, String> {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|socket| socket.local_addr())
        .map(|a| a.port())
        .map_err(|e| format!("no free port: {e}"))
}

/// The statements of the first SQL example of `page`, one on each line.
fn sql_of(page: &str) -> Vec<&str> {
    let example = page.split_once("```sql\n").map_or("", |(_, rest)| rest);
    let example = example.split("```").next().unwrap_or_default();
    assert!(!example.is_empty(), "the page has no SQL example");
    example.lines().filter(|l| !l.is_empty()).collect()
}

/// A running server with one superuser, `postgres`, who needs no password.
#[derive(Debug)]
pub struct Cluster {
    dir: PathBuf,
    bin: PathBuf,
    port: u16,
}

impl Cluster {
    /// Start a server. `settings` gets its folder, may put files there, and returns further lines of `postgresql.conf`. None when the
    /// integration tests are switched off or this machine has no PostgreSQL programs: the test then says so and passes.
    pub fn start(
        name: &str,
        settings: impl FnMut(&Path) -> Result<String, String>,
    ) -> Option<Cluster> {
        let bin = usable_programs()?;
        let dir = std::env::temp_dir().join(format!("headla-pg-{name}-{}", std::process::id()));
        match Self::start_on(dir, bin, free_port, settings) {
            Ok(cluster) => Some(cluster),
            Err(e) => panic!("could not start the throw-away PostgreSQL: {e}"),
        }
    }

    /// Try up to [`TRIES`] times, each with the next port of `port` and a clean folder. The error is that of the last try, with the end
    /// of the server's log: a setting that PostgreSQL refuses fails every try.
    fn start_on(
        dir: PathBuf,
        bin: PathBuf,
        mut port: impl FnMut() -> Result<u16, String>,
        mut settings: impl FnMut(&Path) -> Result<String, String>,
    ) -> Result<Cluster, String> {
        let mut last = String::new();
        for _ in 0..TRIES {
            let cluster = Cluster {
                dir: dir.clone(),
                bin: bin.clone(),
                port: port()?,
            };
            match cluster.boot(&mut settings) {
                Ok(()) => return Ok(cluster),
                Err(e) => last = format!("{e}\nlog of the server:\n{}", cluster.log_end()),
            }
        }
        Err(last)
    }

    /// The last lines of the server's log; empty when it wrote none, the read error when it cannot be read.
    fn log_end(&self) -> String {
        log_text(std::fs::read(self.dir.join("log")), LOG_LINES)
    }

    /// A new server with the database user and the database of `docs/connections.md`, made with the SQL of that page: `headla` is no
    /// superuser, may create roles and owns the database `headla`. No other role exists, so what these tests start needs no right that the
    /// page does not name. Returns the server and the address of that user's database.
    pub fn owned_by_a_plain_user(name: &str) -> Option<(Cluster, String)> {
        let cluster = Cluster::start(name, |_| Ok(String::new()))?;
        cluster.run_example_of("connections.md");
        let url = cluster.url("headla", "127.0.0.1", "headla");
        Some((cluster, url))
    }

    fn boot(&self, settings: impl FnOnce(&Path) -> Result<String, String>) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let own = settings(&self.dir)?;
        let quiet = |program: &str| {
            let mut cmd = Command::new("nice");
            cmd.args(["-n", "19"]).arg(self.bin.join(program));
            cmd.arg("-D").arg(self.data());
            cmd
        };
        run(quiet("initdb").args(["-U", "postgres", "--auth=trust", "-E", "UTF8"]))?;
        let conf = self.data().join("postgresql.conf");
        let mut text = std::fs::read_to_string(&conf).map_err(|e| e.to_string())?;
        text.push_str(&format!(
            "\nport = {}\nlisten_addresses = '127.0.0.1'\nunix_socket_directories = '{}'\nfsync = off\n{own}\n",
            self.port,
            self.dir.display(),
        ));
        std::fs::write(&conf, text).map_err(|e| e.to_string())?;
        run(quiet("pg_ctl")
            .arg("-l")
            .arg(self.dir.join("log"))
            .args(["-w", "start"]))
    }

    fn data(&self) -> PathBuf {
        self.dir.join("data")
    }

    /// Run each statement by itself as the superuser.
    pub fn psql(&self, statements: &[&str]) -> Result<(), String> {
        let mut cmd = Command::new(self.bin.join("psql"));
        cmd.args(["-X", "-v", "ON_ERROR_STOP=1", "-d"])
            .arg(self.url("postgres", "127.0.0.1", "postgres"));
        for statement in statements {
            cmd.args(["-c", statement]);
        }
        run(&mut cmd)
    }

    /// Run the first SQL example of the page `docs/<page>` as the superuser.
    pub fn run_example_of(&self, page: &str) {
        let docs = crate::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../../docs");
        let text =
            std::fs::read_to_string(docs.join(page)).unwrap_or_else(|e| panic!("{page}: {e}"));
        assert_eq!(self.psql(&sql_of(&text)), Ok(()), "the example of {page}");
    }

    /// The address of `database` for `user`, with the server named as `host` (`localhost` or 127.0.0.1).
    pub fn url(&self, user: &str, host: &str, database: &str) -> String {
        format!("postgres://{user}@{host}:{}/{database}", self.port)
    }

    /// The line of a shell script after which PostgreSQL's programs are found and connect to this server through its socket, as in the
    /// container of the server.
    pub fn inside(&self) -> String {
        let (bin, dir) = (self.bin.display(), self.dir.display());
        let port = self.port;
        format!("export PATH='{bin}':\"$PATH\" PGHOST='{dir}' PGPORT={port}")
    }

    /// `host:port` of the server.
    pub fn address(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// The path of `file` in the folder of the server.
    pub fn file(&self, file: &str) -> PathBuf {
        self.dir.join(file)
    }
}

impl Drop for Cluster {
    fn drop(&mut self) {
        let stop = &mut Command::new(self.bin.join("pg_ctl"));
        let _ = run(stop
            .arg("-D")
            .arg(self.data())
            .args(["-m", "immediate", "-w", "stop"]));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `start_on` with the programs of this machine; None when it has none or `HEADLA_SKIP_INTEGRATION=1` (`usable_programs` prints the note).
    fn try_start(
        name: &str,
        port: impl FnMut() -> Result<u16, String>,
        settings: impl FnMut(&Path) -> Result<String, String>,
    ) -> Option<Result<Cluster, String>> {
        let bin = usable_programs()?;
        let dir = std::env::temp_dir().join(format!("headla-pg-{name}-{}", std::process::id()));
        Some(Cluster::start_on(dir, bin, port, settings))
    }

    // Closest: `crates/db/tests/tls.rs` starts a server through `start` but never lets the port go; it cannot be extended to take one.
    #[test]
    fn a_taken_first_port_is_followed_by_another_one() {
        let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let first = taken.local_addr().unwrap().port();
        let mut asked = 0;
        let port = || {
            asked += 1;
            if asked == 1 {
                Ok(first)
            } else {
                free_port()
            }
        };
        let Some(started) = try_start("port-taken", port, |_| Ok(String::new())) else {
            return;
        };
        let cluster = started.expect("the second port is free");
        assert_ne!(cluster.port, first);
        assert_eq!(cluster.psql(&["select 1"]), Ok(()));
    }

    // Closest: the test above; it cannot be extended because the setting must fail on every try.
    #[test]
    fn a_setting_that_postgresql_refuses_fails_with_its_log() {
        let mut asked = 0;
        let port = || {
            asked += 1;
            free_port()
        };
        let refused = |_: &Path| Ok("shared_buffers = 'nonsense'".to_string());
        let Some(started) = try_start("setting-refused", port, refused) else {
            return;
        };
        let error = started.expect_err("PostgreSQL refuses the setting");
        assert!(error.contains("shared_buffers"), "{error}");
        assert!(error.contains("log of the server"), "{error}");
        assert_eq!(asked, TRIES);
    }
}
