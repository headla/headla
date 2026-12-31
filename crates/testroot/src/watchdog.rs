//! A watchdog for code that may loop forever. A call that never returns holds the whole test run, so a fault that loops shows only as
//! a run that timed out, never as a failed test. [`finishes_within`] runs the work on its own thread and ends the run with a failure
//! (exit code 101, as a failed test run) when the work does not finish in time, or stops with a panic: a fault that makes the work
//! panic can make another test of the same code loop, and that test would still hold the run. A test that uses it sorts first in its
//! module, so it starts before the tests that would loop.

use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

/// Runs `work` and waits at most `seconds` for it. A `work` that panics, or is still running after that time, ends the whole test run
/// with a failure that names `what`.
pub fn finishes_within(seconds: u64, what: &str, work: impl FnOnce() + Send + 'static) {
    let (done, finished) = channel();
    std::thread::spawn(move || {
        work();
        done.send(()).ok();
    });
    match finished.recv_timeout(Duration::from_secs(seconds)) {
        Ok(()) => {}
        Err(RecvTimeoutError::Disconnected) => stop(&format!("{what} stopped with a panic")),
        Err(RecvTimeoutError::Timeout) => stop(&format!(
            "{what} did not finish in {seconds} s: it loops forever"
        )),
    }
}

/// Ends the test run with a failure, whatever the other tests are doing.
fn stop(why: &str) {
    eprintln!("{why}");
    std::process::exit(101);
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest test: `a_bounded_time_is_enough_to_read_every_kind_of_token` in crates/arch/src/duplication/tokens_tests.rs, which
    // keeps its own copy of the watchdog; a loop or a panic ends this run, so only the end that returns can be checked here.
    #[test]
    fn work_that_finishes_in_time_passes() {
        let (seen, saw) = std::sync::mpsc::channel();
        finishes_within(5, "a send", move || seen.send(7).unwrap_or_default());
        assert_eq!(
            saw.try_recv(),
            Ok(7),
            "the work ran before the call returned"
        );
    }
}
