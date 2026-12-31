//! Reading what the server writes to its log: a `tracing` subscriber that keeps the text. Tests that
//! use it take turns (`TURN`), because a subscriber set for one thread must not race with another's.

#![allow(dead_code)]

use std::io;
use std::sync::{Arc, Mutex, OnceLock};
use tracing::{Dispatch, Level};
use tracing_subscriber::fmt::MakeWriter;

/// Keeps what the subscriber writes.
#[derive(Clone, Default)]
pub struct Sink(Arc<Mutex<Vec<u8>>>);

impl io::Write for Sink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Ok(mut all) = self.0.lock() {
            all.extend_from_slice(buf);
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Sink {
    type Writer = Sink;
    fn make_writer(&'a self) -> Sink {
        self.clone()
    }
}

impl Sink {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().map(|v| v.clone()).unwrap_or_default()).into_owned()
    }

    /// The lines that are security events.
    pub fn events(&self) -> Vec<String> {
        self.text()
            .lines()
            .filter(|l| l.contains("headla::security") && l.contains("event="))
            .map(String::from)
            .collect()
    }
}

/// The tests of this file take turns: a `tracing` subscriber set for one test thread must not
/// race with the one of another test when the log call sites are registered.
pub static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A subscriber that nobody reads and that lives as long as the tests. While only one subscriber lives, `tracing` asks just the thread that
/// reaches a log line first whether anyone wants it, and keeps the answer: a test without a capture, on another thread, would then turn the
/// line off for the test that captures it. With a second one it asks every subscriber.
static SECOND: OnceLock<Dispatch> = OnceLock::new();

/// A subscriber that writes what is logged at `most` and above into `sink`.
fn writes_to(sink: Sink, most: Level) -> Dispatch {
    let lines = tracing_subscriber::fmt().with_writer(sink).with_ansi(false);
    Dispatch::new(lines.with_max_level(most).finish())
}

/// Log at `info` into the returned sink until the guard is dropped.
pub async fn capture() -> (Sink, impl Sized) {
    capture_at(Level::INFO).await
}

/// [`capture`] at the level `most`, as with `RUST_LOG=debug` for [`Level::DEBUG`].
pub async fn capture_at(most: Level) -> (Sink, impl Sized) {
    let turn = TURN.lock().await;
    let sink = Sink::default();
    SECOND.get_or_init(|| writes_to(Sink::default(), Level::INFO));
    let default = tracing::dispatcher::set_default(&writes_to(sink.clone(), most));
    // A log call site caches whether anyone listens the first time it runs. If that happened on a
    // thread with no subscriber (a blocking-pool thread, another test), the site would stay silent
    // for this subscriber too; recompute the cache now that it is set.
    tracing::callsite::rebuild_interest_cache();
    (sink, (turn, default))
}
