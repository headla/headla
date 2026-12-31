//! The server as a process of its own, so its memory is its own: where its binary is, starting it on a throw-away schema, how long
//! it takes to answer, and its resident memory (read with `ps`) at rest and at the peak of a load.

use super::http::Api;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The binary to measure: `HEADLA_BENCH_BIN`, else the release build, else the debug build (whose numbers say so).
/// Returns the path and whether it is a release build.
pub fn binary() -> Result<(PathBuf, bool), String> {
    if let Ok(p) = crate::env::get("HEADLA_BENCH_BIN") {
        let path = PathBuf::from(p);
        let release = !path.to_string_lossy().contains("/debug/");
        return path
            .is_file()
            .then_some((path.clone(), release))
            .ok_or(format!("{} is not a file", path.display()));
    }
    let target =
        crate::env::get("CARGO_TARGET_DIR").map_or_else(|_| PathBuf::from("target"), PathBuf::from);
    for (profile, release) in [("release", true), ("debug", false)] {
        let path = target.join(profile).join("headla");
        if path.is_file() {
            return Ok((path, release));
        }
    }
    Err(
        "no headla binary: build it with `cargo build --release -p headla` (bench/run.sh does)"
            .into(),
    )
}

/// The resident memory of a process in kilobytes, read with `ps`; None when it is gone or `ps` does not answer.
pub fn rss_kb(pid: u32) -> Option<u64> {
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    parse_rss(&String::from_utf8_lossy(&out.stdout))
}

/// The number `ps -o rss=` prints.
pub fn parse_rss(text: &str) -> Option<u64> {
    text.split_whitespace().next()?.parse().ok()
}

/// A server process under test.
pub struct Server {
    child: Child,
    pub port: u16,
    /// The folder of its files: one of its own, since a folder holds the files of one project (issue #1863).
    files: PathBuf,
}

impl Server {
    /// Start `binary serve` on a free port, in `schema`, with the demo logins under `password` and no rate limit.
    pub fn start(binary: &PathBuf, schema: &str, password: &str) -> Result<Server, String> {
        let port = free_port()?;
        let files = std::env::temp_dir().join(format!("headla-bench-files-{schema}"));
        let _ = std::fs::remove_dir_all(&files);
        let child = Command::new(binary)
            .args(["serve", "--port", &port.to_string()])
            .env("DB_SCHEMA", schema)
            .env("HEADLA_FILES_DIR", &files)
            .env("HEADLA_DEMO", "1")
            // The run may have the password from a file; the server is given it once.
            .env_remove("HEADLA_DEMO_PASSWORD_FILE")
            .env("HEADLA_DEMO_PASSWORD", password)
            .env("HEADLA_RATE_LIMIT", "0")
            .env("HEADLA_RATE_LIMIT_WRITES", "0")
            .env("RUST_LOG", "error")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("could not start {}: {e}", binary.display()))?;
        Ok(Server { child, port, files })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn base(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Wait until the server answers its health check; the time it took from now. An error if it does not in `limit`.
    pub async fn ready(&mut self, limit: Duration) -> Result<Duration, String> {
        let api = Api::new(&self.base());
        let started = Instant::now();
        while started.elapsed() < limit {
            if let Ok(Some(status)) = self.child.try_wait() {
                return Err(format!("the server stopped while starting ({status})"));
            }
            if api.call("GET", "/server/health", None).await.ok() {
                return Ok(started.elapsed());
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        Err(format!(
            "the server did not answer within {} s",
            limit.as_secs()
        ))
    }

    /// Stop the server and wait for it.
    pub fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.files);
    }
}

/// A port nobody listens on.
fn free_port() -> Result<u16, String> {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .map_err(|e| format!("no free port: {e}"))
}

/// Watches the resident memory of a process and keeps the largest value.
pub struct Peak {
    top: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
}

impl Peak {
    /// Sample `pid` every 200 ms until [`Peak::finish`].
    pub fn watch(pid: u32) -> Peak {
        let (top, stop) = (
            Arc::new(AtomicU64::new(0)),
            Arc::new(AtomicBool::new(false)),
        );
        let (t, s) = (top.clone(), stop.clone());
        std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                if let Some(kb) = rss_kb(pid) {
                    t.fetch_max(kb, Ordering::Relaxed);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        });
        Peak { top, stop }
    }

    /// Stop watching; the largest resident memory seen, in kilobytes.
    pub fn finish(self) -> u64 {
        self.stop.store(true, Ordering::Relaxed);
        self.top.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_ps_prints_is_read() {
        assert_eq!(parse_rss("  81234\n"), Some(81234));
        assert_eq!(parse_rss("81234 \n"), Some(81234));
        assert_eq!(parse_rss(""), None);
        assert_eq!(parse_rss("RSS"), None);
    }

    #[test]
    fn this_process_has_a_resident_size() {
        assert!(rss_kb(std::process::id()).is_some_and(|kb| kb > 1000));
        assert_eq!(rss_kb(u32::MAX - 1), None);
    }

    #[test]
    fn the_peak_is_the_largest_value_seen() {
        let peak = Peak::watch(std::process::id());
        std::thread::sleep(Duration::from_millis(450));
        assert!(peak.finish() > 1000);
    }
}
