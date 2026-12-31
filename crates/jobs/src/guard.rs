//! The last resort for panics in background work (OWASP ASVS 5.0.0 V16.5.4: "a last resort error
//! handler is defined which will catch all unhandled exceptions ... to avoid losing error details
//! that must go to log files and to ensure that an error does not take down the entire application
//! process"). A job handler is guarded in `runner.rs`; the loops beside the workers (the outbox relay,
//! the schedule tickers, the event rules) run each pass through [`survive`], so a panic in one pass is
//! logged with its message and the loop goes on instead of ending without a word.

use futures::FutureExt;
use std::future::Future;
use std::panic::AssertUnwindSafe;

/// The words of a panic: the text it was raised with, or a note when it had none.
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic without a message".into())
}

/// Run one pass of a loop. A panic in it is logged (what ran and what it said) and gives None.
pub(crate) async fn survive<T>(what: &str, pass: impl Future<Output = T>) -> Option<T> {
    match AssertUnwindSafe(pass).catch_unwind().await {
        Ok(done) => Some(done),
        Err(panic) => {
            let message = panic_message(panic.as_ref());
            tracing::error!(%what, %message, "a background pass panicked; the loop goes on");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_panicking_pass_is_none_and_the_next_pass_runs() {
        let broken: Option<u32> = survive("a test pass", async { panic!("broke") }).await;
        assert_eq!(broken, None);
        assert_eq!(survive("a test pass", async { 7 }).await, Some(7));
    }

    #[test]
    fn the_words_of_a_panic_are_kept() {
        let text = std::panic::catch_unwind(|| panic!("plain words")).unwrap_err();
        assert_eq!(panic_message(text.as_ref()), "plain words");
        let formatted = std::panic::catch_unwind(|| panic!("run {}", 3)).unwrap_err();
        assert_eq!(panic_message(formatted.as_ref()), "run 3");
        let other = std::panic::catch_unwind(|| std::panic::panic_any(5u8)).unwrap_err();
        assert_eq!(panic_message(other.as_ref()), "a panic without a message");
    }
}
