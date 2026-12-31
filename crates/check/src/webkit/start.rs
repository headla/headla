//! The WebDriver server of WebKit as a process of its own (issue #390): started inside `xvfb-run -a`, so the browser it starts
//! draws on a display in memory and never on a desktop, in a process group of its own, so that stopping it also stops the display,
//! the browser and the browser's helper processes.

use super::find::Found;
use crate::bench::http::Api;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// How long the driver may take to answer its status.
const READY: Duration = Duration::from_secs(30);

/// How long the driver, the browser and the display may take to end by themselves when they are stopped.
const STOP: Duration = Duration::from_secs(5);

/// A running WebDriver server; stopped when dropped.
pub struct Driver {
    child: Child,
    pub api: Api,
}

impl Driver {
    /// Start the driver of `found` on a free port and wait until it answers.
    pub async fn start(found: &Found) -> Result<Driver, String> {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map(|a| a.port())
            .map_err(|e| format!("no free port for WebKitWebDriver: {e}"))?;
        let mut driver = Driver::spawn(found, port)?;
        driver.ready(READY).await?;
        Ok(driver)
    }

    /// The process of the driver of `found`, told to listen on `port`.
    fn spawn(found: &Found, port: u16) -> Result<Driver, String> {
        let child = command(found, port)
            .spawn()
            .map_err(|e| format!("could not start {}: {e}", found.driver.display()))?;
        Ok(Driver {
            child,
            api: Api::new(&format!("http://127.0.0.1:{port}")),
        })
    }

    /// Wait until the driver says it is ready, for at most `limit` (also when the port accepts and never answers).
    async fn ready(&mut self, limit: Duration) -> Result<(), String> {
        tokio::time::timeout(limit, self.answers())
            .await
            .map_err(|_| {
                format!(
                    "WebKitWebDriver did not answer within {} s",
                    limit.as_secs()
                )
            })?
    }

    /// Ask the driver for its status until it is ready, or an error when its process ends.
    async fn answers(&mut self) -> Result<(), String> {
        loop {
            if let Ok(Some(status)) = self.child.try_wait() {
                return Err(format!("WebKitWebDriver stopped while starting ({status})"));
            }
            let status = self.api.call("GET", "/status", None).await;
            if status.ok() && status.json()["value"]["ready"] == true {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Has every process of the group ended (`xvfb-run`, the display, the driver, the browser and its helpers)?
    fn ended(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
            && !quiet("kill", &["-0", "--", &format!("-{}", self.child.id())])
    }
}

/// The command that runs the driver of `found` on `port` inside the display in memory. `xvfb-run` sets only `DISPLAY`, and GTK tries
/// Wayland first, so on a Wayland desktop the browser would open a real window there: GTK is told to use X11 only.
fn command(found: &Found, port: u16) -> Command {
    let mut command = Command::new(&found.display);
    command
        .arg("-a")
        .arg(&found.driver)
        .arg(format!("--port={port}"))
        .env("GDK_BACKEND", "x11")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    command
}

/// Run a small program without output: did it succeed?
fn quiet(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

impl Drop for Driver {
    /// Ask the children of `xvfb-run` (the driver and the display) to end, not `xvfb-run` itself: it then ends by itself and
    /// removes its temporary folder, which a signal would keep it from. What still runs after [`STOP`] is killed.
    fn drop(&mut self) {
        let leader = self.child.id().to_string();
        quiet("pkill", &["-TERM", "-P", &leader]);
        let asked = Instant::now();
        while asked.elapsed() < STOP {
            if self.ended() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        quiet("kill", &["-KILL", "--", &format!("-{leader}")]);
        let _ = self.child.wait();
    }
}

#[cfg(test)]
#[path = "start_tests.rs"]
pub mod tests;
