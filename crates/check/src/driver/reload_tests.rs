//! Tests of the reload that waits for the new document (issue #1837).
//!
//! Closest existing test: `texts_tests::the_wait_ends_on_the_wanted_text_and_returns_it` is the nearest driver test with no
//! browser (a scripted read, no real page). It waits for a text, not for a document to change, so it cannot be extended.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

#[tokio::test]
async fn the_wait_does_not_end_while_the_old_document_stands() {
    let n = AtomicUsize::new(0);
    let script = [
        "old complete",
        "old complete",
        "new loading",
        "new complete",
        "late",
    ];
    let got = new_document(Duration::from_secs(5), || async {
        Ok(script[n.fetch_add(1, Ordering::SeqCst)].to_string())
    })
    .await;
    assert_eq!(got, Ok(()));
    assert_eq!(
        n.load(Ordering::SeqCst),
        4,
        "no read after the new document"
    );
}

#[tokio::test]
async fn a_read_that_fails_while_the_page_changes_is_read_again() {
    let n = AtomicUsize::new(0);
    let got = new_document(Duration::from_secs(5), || async {
        match n.fetch_add(1, Ordering::SeqCst) {
            0 => Err("Execution context was destroyed".to_string()),
            _ => Ok("new complete".to_string()),
        }
    })
    .await;
    assert_eq!(got, Ok(()));
    assert_eq!(n.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn an_old_document_that_never_goes_times_out_and_says_so() {
    let got = new_document(Duration::from_millis(250), || async {
        Ok("old complete".to_string())
    })
    .await;
    let said = got.expect_err("the old document stays");
    assert!(said.contains("the page to reload"), "{said}");
}

/// Closest test: `the_wait_does_not_end_while_the_old_document_stands` above, which also scripts the reads; this one scripts the three
/// parts of `reload_in` and checks their order, which the browser test cannot catch (the page does not answer a read once the reload has started).
#[tokio::test]
async fn a_reload_marks_the_old_window_before_it_starts_and_waits_after() {
    use std::sync::Mutex;
    let log = Mutex::new(Vec::new());
    let note = |what: &'static str| log.lock().unwrap().push(what);
    let got = reload_in(
        || async {
            note("mark");
            Ok(())
        },
        || async {
            note("start");
            Ok(())
        },
        || async {
            note("read");
            Ok("new complete".to_string())
        },
        Duration::from_secs(5),
    )
    .await;
    assert_eq!(got, Ok(()));
    assert_eq!(*log.lock().unwrap(), ["mark", "start", "read"]);
}

#[test]
fn only_a_complete_document_without_the_mark_is_new() {
    assert!(is_new("new complete"));
    for read in ["old complete", "new loading", "new interactive", ""] {
        assert!(!is_new(read), "{read:?}");
    }
}

/// Closest test: `a_step_starts_in_the_browser_as_it_was_after_the_sign_in` in `fresh.rs`, which also signs in a real browser. A reload in a real browser cannot be caught between two documents every time (the page does not answer
/// a read once the reload has started), so this one checks the two halves the helper relies on: the mark makes a read say `old`, and a
/// new document says `new complete` without it.
#[tokio::test]
#[ignore = "starts a server in this process (PostgreSQL and Redis) and the test browser; the cloud runs it"]
async fn the_mark_makes_the_old_document_read_old_and_a_reload_clears_it() {
    let (_target, a) = crate::driver::signed_in::signed_in().await;
    let before: String = a.eval(READ).await.unwrap();
    // `reload` marks the old window itself: a marker of this test, with no `mark_old` before the call, is gone right after it.
    a.eval::<bool>("(window.__test = 1, true)").await.unwrap();
    a.reload().await.unwrap();
    let marker: String = a.eval("typeof window.__test").await.unwrap();
    a.mark_old().await.unwrap();
    let marked: String = a.eval(READ).await.unwrap();
    a.reload().await.unwrap();
    let after: String = a.eval(READ).await.unwrap();
    a.close().await;
    assert!(is_new(&before), "{before}");
    assert_eq!(marker, "undefined", "the old window stood after the reload");
    assert_eq!(marked, "old complete");
    assert!(is_new(&after), "{after}");
}
