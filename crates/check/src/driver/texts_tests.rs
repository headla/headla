//! Tests of the wait for a text (issue #882).
//!
//! Closest existing test: `wait::tests::the_wait_ends_when_the_condition_holds_and_returns_what_was_found`. It tests `until`,
//! whose probe gives only `Some` or `None`; these tests need the last text or read error in the timeout message, which `until`
//! never sees, so they cannot extend it.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

#[tokio::test]
async fn the_wait_ends_on_the_wanted_text_and_returns_it() {
    let n = AtomicUsize::new(0);
    let script = ["", "auth-login-keep-signed-in", "Keep me signed in", "late"];
    let got = text_when(
        "the label",
        Duration::from_secs(5),
        || async { Ok(script[n.fetch_add(1, Ordering::SeqCst)].to_string()) },
        |t| t == "Keep me signed in",
    )
    .await;
    assert_eq!(got, Ok("Keep me signed in".to_string()));
    assert_eq!(n.load(Ordering::SeqCst), 3, "no read after the wanted text");
}

#[tokio::test]
async fn a_text_that_never_comes_times_out_and_names_the_last_text_read() {
    let got = text_when(
        "\"Keep me signed in\"",
        Duration::from_millis(250),
        || async { Ok("auth-login-keep-signed-in".to_string()) },
        |t| t == "Keep me signed in",
    )
    .await;
    assert_eq!(
        got,
        Err("timed out after 1 s waiting for \"Keep me signed in\"; the page says \"auth-login-keep-signed-in\"".to_string())
    );
}

#[tokio::test]
async fn a_read_that_keeps_failing_gives_its_error_not_an_empty_text() {
    let got = text_when(
        "the title",
        Duration::from_millis(250),
        || async { Err::<String, _>("Execution context was destroyed".to_string()) },
        |t| t.is_empty(),
    )
    .await;
    assert_eq!(
        got,
        Err("timed out after 1 s waiting for the title; the last read failed: Execution context was destroyed".to_string())
    );
}

// Extends this file, the tests of what an element says: a text built by Fluent from placeables carries the isolation marks
// U+2066 to U+2069 around each value (issue #1055), so a step that compares the whole text first takes them out.
#[test]
fn plain_takes_out_the_isolation_marks_and_the_outer_spaces() {
    let hint = " \u{2068}Random code\u{2069} and \u{2068}Time-ordered code\u{2069} can be swapped later.\n";
    assert_eq!(
        plain(hint),
        "Random code and Time-ordered code can be swapped later."
    );
    assert_eq!(plain("\u{2066}a\u{2067}b\u{2069}"), "ab");
    assert_eq!(plain("No marks here"), "No marks here");
}
