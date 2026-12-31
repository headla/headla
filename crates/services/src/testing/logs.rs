//! What the code under test logged: the `event` field of every log line written on this thread while the capture is held, so a
//! test can show which lines a path writes and which it does not (issue #853); or every line whole, to show what it tells.

use std::sync::{Arc, Mutex, OnceLock};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::subscriber::DefaultGuard;
use tracing::{Dispatch, Event, Metadata, Subscriber};

/// The `event` names logged so far.
pub type Logged = Arc<Mutex<Vec<String>>>;

/// A subscriber that receives nothing and lives as long as the tests. While only one subscriber lives, `tracing` asks just the
/// thread that reaches a log line first whether anyone wants it, and keeps the answer: a test without a capture, on another thread,
/// would then turn the line off for the test that captures it. With a second one it asks every subscriber.
static SECOND: OnceLock<Dispatch> = OnceLock::new();

/// Start capturing the log lines of this thread; the capture ends when the guard is dropped.
pub fn capture() -> (Logged, DefaultGuard) {
    start(false)
}

fn start(whole: bool) -> (Logged, DefaultGuard) {
    let capture = |logged| Capture { logged, whole };
    SECOND.get_or_init(|| Dispatch::new(capture(Logged::default())));
    let logged = Logged::default();
    let guard = tracing::subscriber::set_default(capture(logged.clone()));
    (logged, guard)
}

/// Start capturing every log line of this thread whole, each as its `field=value` pairs, so a test can show what a line tells (issue #289).
pub fn capture_lines() -> (Logged, DefaultGuard) {
    start(true)
}

/// The names logged so far, in order.
pub fn names(logged: &Logged) -> Vec<String> {
    logged.lock().map(|l| l.clone()).unwrap_or_default()
}

struct Capture {
    logged: Logged,
    /// Every field of every line, not only the `event` name.
    whole: bool,
}

/// Every field of a line, as `name=value` pairs.
struct Line(String);

impl Visit for Line {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.0.push_str(&format!("{}={value:?} ", field.name()));
    }
}

struct EventName(Option<String>);

impl Visit for EventName {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "event" {
            self.0 = Some(value.into());
        }
    }
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "event" {
            self.0 = Some(format!("{value:?}"));
        }
    }
}

impl Subscriber for Capture {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &Event<'_>) {
        let name = if self.whole {
            let mut line = Line(String::new());
            event.record(&mut line);
            Some(line.0)
        } else {
            let mut name = EventName(None);
            event.record(&mut name);
            name.0
        };
        if let (Some(name), Ok(mut logged)) = (name, self.logged.lock()) {
            logged.push(name);
        }
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}
