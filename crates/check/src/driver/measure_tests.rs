//! Tests of the look-up of an element that the page may draw anew (issue #1673).
//!
//! Closest existing tests: `texts_tests.rs` (`text_when`) is the same kind of wait; it reads a text and cannot say "the element
//! was not there, ask again", which is what these tests need, so they cannot extend it.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

#[tokio::test]
async fn an_element_drawn_anew_is_asked_for_again_and_found() {
    let n = AtomicUsize::new(0);
    let got = find_with("[data-testid=save]", Duration::from_secs(5), || async {
        // The first two looks fall into the redraw: the element is gone.
        Ok(if n.fetch_add(1, Ordering::SeqCst) >= 2 {
            Look::Found([1.0, 2.0, 3.0, 4.0])
        } else {
            Look::Gone
        })
    })
    .await;
    assert_eq!(got, Ok([1.0, 2.0, 3.0, 4.0]));
    assert_eq!(
        n.load(Ordering::SeqCst),
        3,
        "no look after the element was found"
    );
}

#[tokio::test]
async fn an_element_that_never_comes_gives_an_error_that_names_the_selector() {
    let got: Result<[f64; 4], String> =
        find_with("[data-testid=save]", Duration::from_millis(250), || async {
            Ok(Look::Gone)
        })
        .await;
    let e = got.unwrap_err();
    assert!(
        e.contains("[data-testid=save]") && e.contains("not on the page"),
        "{e}"
    );
}

#[tokio::test]
async fn a_look_that_keeps_failing_names_the_selector_and_the_failure() {
    let got: Result<[f64; 4], String> = find_with("#x", Duration::from_millis(250), || async {
        Err("Execution context was destroyed".to_string())
    })
    .await;
    let e = got.unwrap_err();
    assert!(
        e.contains("#x") && e.contains("Execution context was destroyed"),
        "{e}"
    );
}

#[test]
fn the_script_looks_up_and_uses_the_element_in_one_go() {
    let js = script("#a", "return 1;");
    assert!(
        js.contains("const el = document.querySelector(\"#a\"); if (!el) return { gone: true };"),
        "{js}"
    );
}

#[tokio::test]
async fn a_script_that_threw_on_a_found_element_is_reported_at_once_and_not_as_a_missing_element() {
    let n = AtomicUsize::new(0);
    let got: Result<[f64; 4], String> = find_with("#x", Duration::from_secs(5), || async {
        n.fetch_add(1, Ordering::SeqCst);
        Ok(Look::Failed("el.nope is not a function".to_string()))
    })
    .await;
    let e = got.unwrap_err();
    assert!(
        e.contains("#x")
            && e.contains("el.nope is not a function")
            && !e.contains("not on the page"),
        "{e}"
    );
    assert_eq!(
        n.load(Ordering::SeqCst),
        1,
        "a thrown script is not asked again"
    );
}

#[test]
fn the_page_tells_a_gone_element_from_a_value_and_from_a_failure() {
    use serde_json::json;
    let look = |v| look_of::<[f64; 2]>(v);
    assert!(matches!(look(json!({ "gone": true })), Look::Gone));
    assert!(matches!(
        look(json!({ "value": [1.0, 2.0] })),
        Look::Found([1.0, 2.0])
    ));
    assert!(matches!(look(json!({ "failed": "boom" })), Look::Failed(m) if m == "boom"));
    // A value of the wrong kind was found on an element: a failure that stops at once, not a missing element.
    assert!(
        matches!(look(json!({ "value": "not a box" })), Look::Failed(m) if m.contains("wrong kind"))
    );
}

#[test]
fn the_script_wraps_the_body_so_a_throw_and_a_missing_element_have_their_own_answer() {
    let js = script("#a", "return 1;");
    assert!(js.contains("return { gone: true }"), "{js}");
    assert!(js.contains("catch (e)") && js.contains("failed:"), "{js}");
}

#[test]
fn a_missing_element_does_not_count_as_still() {
    assert_eq!(still_count("1,2,3,4", "1,2,3,4", 0), 1);
    assert_eq!(still_count("1,2,3,4", "1,2,3,4", 1), 2);
    assert_eq!(still_count("1,2,3,4", "1,2,3,5", 1), 0);
    // The element is gone for two reads in a row: both read '' and the wait must not end on them.
    assert_eq!(still_count("", "", 0), 0);
    assert_eq!(still_count("", "", 1), 0);
}

#[test]
fn a_pair_script_gives_gone_when_either_element_is_missing() {
    let js = script_with("#a", Some("#b"), "return 1;");
    assert!(
        js.contains(
            "const other = document.querySelector(\"#b\"); if (!other) return { gone: true };"
        ),
        "{js}"
    );
}
