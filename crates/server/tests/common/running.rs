//! A process of the built `headla` binary: started, listened to and stopped with a signal. Windows has no SIGTERM.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

/// How long a start may take on a busy build machine.
pub const START: Duration = Duration::from_secs(60);

/// How long an ordered stop may take. Idle workers end at once; less than the 30 s that running jobs get, so a stop that only
/// ends because that time ran out fails the test.
pub const STOP: Duration = Duration::from_secs(20);

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A port that was free a moment ago: with port 0 the server would not say which one it took.
pub fn free_port() -> u16 {
    let free = TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr());
    free.expect("a free port").port()
}

/// Where a process on the project in `schema` keeps its files. A schema has the name of one of an earlier run whose test process had the same
/// number, and a folder it left would be another project's (issue #1863), so the folder has a word of this test process too.
pub fn files_of(schema: &str) -> PathBuf {
    static RUN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let run = RUN.get_or_init(headla::libs::core::random_token);
    std::env::temp_dir().join(format!("{schema}-{}", &run[..8]))
}

/// How a process ended, and every line it printed and logged.
pub struct Ended {
    pub status: ExitStatus,
    pub said: Vec<String>,
}

impl Ended {
    /// It ended in order, before it was ready to serve.
    pub fn in_order_before_it_was_ready(&self, what: &str) {
        assert_eq!(self.status.code(), Some(0), "{what}: {}", self.status);
        let ready = |l: &String| l.starts_with("Press Ctrl+C to stop");
        assert!(!self.said.iter().any(ready), "{what}: {:?}", self.said);
    }
}

/// A `headla` process that runs until it is stopped. It is killed when the test ends before that.
pub struct Running {
    child: Child,
    lines: Receiver<String>,
    /// What it said before it was ready.
    pub said: Vec<String>,
    /// The name its database connections carry in `pg_stat_activity`: no other process has it.
    pub name: String,
}

impl Running {
    /// Start `headla` with `args` on the project in `schema` and the variables `more`, and wait until it says how to stop it.
    pub fn start(args: &[&str], schema: &str, more: &[(&str, &str)]) -> Running {
        let mut running = Running::spawn(args, schema, more);
        running.until_it_says("Press Ctrl+C to stop");
        running
    }

    /// Wait until a line it prints or logs has `words`, and keep the lines before it.
    pub fn until_it_says(&mut self, words: &str) {
        let limit = Instant::now() + START;
        loop {
            let left = limit.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) if line.contains(words) => return,
                Ok(line) => self.said.push(line),
                Err(why) => panic!("no \"{words}\" ({why}): {:?}", self.said),
            }
        }
    }

    /// Start `headla` and return at once, before it is ready.
    pub fn spawn(args: &[&str], schema: &str, more: &[(&str, &str)]) -> Running {
        let mut running = Running::silent(args, schema, more);
        let out = running.child.stdout.take().expect("its output is a pipe");
        let log = running.child.stderr.take().expect("its log is a pipe");
        let (send, lines) = channel();
        read_lines(out, send.clone());
        read_lines(log, send);
        running.lines = lines;
        running
    }

    /// Start `headla` and read what it says until it is ready; then both its outputs are closed, as after `headla serve | head`.
    pub fn unread(args: &[&str], schema: &str) -> Running {
        let mut running = Running::silent(args, schema, &[]);
        let out = running.child.stdout.take().expect("its output is a pipe");
        let ready = BufReader::new(out)
            .lines()
            .map_while(Result::ok)
            .any(|line| line.starts_with("Press Ctrl+C to stop"));
        drop(running.child.stderr.take());
        assert!(ready, "headla did not start");
        running
    }

    /// Start `headla` with an output that is closed before its first line, as after `headla serve | true`. The log is read when it is
    /// `logged`, else it is closed too.
    pub fn unheard(args: &[&str], schema: &str, more: &[(&str, &str)], logged: bool) -> Running {
        let mut running = Running::silent(args, schema, more);
        drop(running.child.stdout.take());
        let log = running.child.stderr.take().expect("its log is a pipe");
        if logged {
            let (send, lines) = channel();
            read_lines(log, send);
            running.lines = lines;
        }
        running
    }

    /// Start `headla`, whose outputs nobody reads yet.
    fn silent(args: &[&str], schema: &str, more: &[(&str, &str)]) -> Running {
        let name = format!("{schema}_run{}", NEXT.fetch_add(1, Ordering::SeqCst));
        let url = headla_testkit::database_url();
        let joiner = if url.contains('?') { '&' } else { '?' };
        let child = Command::new(env!("CARGO_BIN_EXE_headla"))
            .args(args)
            .env(
                "DATABASE_URL",
                format!("{url}{joiner}application_name={name}"),
            )
            .env("DB_SCHEMA", schema)
            .env("HEADLA_FILES_DIR", files_of(schema))
            .envs(more.iter().copied())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the headla binary runs");
        Running {
            child,
            lines: channel().1,
            said: Vec::new(),
            name,
        }
    }

    /// The whole answer of the server on `port` to `GET path`, sent without a token.
    pub fn get(&self, port: u16, path: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("it listens");
        stream.set_read_timeout(Some(STOP)).expect("a limit");
        let request = format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).expect("it reads");
        let mut answer = String::new();
        let read = stream.read_to_string(&mut answer);
        assert!(read.is_ok(), "{read:?} {answer}");
        answer
    }

    /// The server listens where it says, and answers there (issue #1487: the binary, not only the library, serves its connections).
    pub fn answers_at(&self, port: u16) {
        let admin = format!("http://127.0.0.1:{port}/admin");
        let named = |l: &String| l.trim_start().starts_with("Admin:") && l.ends_with(&admin);
        assert!(self.said.iter().any(named), "{:?}", self.said);
        let answer = self.get(port, "/server/ping");
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    }

    /// Send `signal` to the process.
    pub fn signal(&self, signal: &str) {
        let sent = Command::new("kill")
            .args([signal, &self.child.id().to_string()])
            .status();
        assert!(sent.expect("kill runs").success());
    }

    /// Wait for the end of the process, which was asked to stop.
    pub fn ended(self) -> Ended {
        self.ended_within(STOP)
    }

    /// Wait at most `limit` for the end of the process.
    pub fn ended_within(mut self, limit: Duration) -> Ended {
        let asked = Instant::now();
        let status = loop {
            if let Some(status) = self.child.try_wait().expect("its state can be read") {
                break status;
            }
            let waited = asked.elapsed();
            assert!(waited < limit, "still running after {waited:?}");
            std::thread::sleep(Duration::from_millis(50));
        };
        let mut said = std::mem::take(&mut self.said);
        while let Ok(line) = self.lines.recv_timeout(STOP) {
            said.push(line);
        }
        Ended { status, said }
    }

    /// Send `signal` to the process and wait for its end.
    pub fn stopped_by(self, signal: &str) -> Ended {
        self.signal(signal);
        self.ended()
    }
}

/// Send each line of `from` to `to`. It reads to the end, also after the test stopped listening: the process must never write to a
/// closed pipe.
fn read_lines(from: impl Read + Send + 'static, to: Sender<String>) {
    std::thread::spawn(move || {
        for line in BufReader::new(from).lines().map_while(Result::ok) {
            let _ = to.send(line);
        }
    });
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
