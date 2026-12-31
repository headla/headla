//! Tests of the one request that makes a copy (issue #1191). A file of its own: the closest test,
//! `two_requests_at_once_for_one_copy_resize_a_picture_of_any_size_once` (serve_photos_tests.rs), asks for one copy only and does not see what is
//! remembered after it.

use super::*;

#[test]
fn a_copy_waits_for_the_same_copy_only_and_is_forgotten_when_no_request_needs_it() {
    let making = Making::default();
    let now = |key: &str| making.of(key).try_lock_owned().ok();
    let first = now("a");
    assert!(first.is_some());
    assert!(now("a").is_none(), "it waits");
    let other = now("b");
    assert!(other.is_some(), "another copy does not wait");
    drop(first);
    assert!(now("a").is_some(), "its turn");
    drop(now("c"));
    assert_eq!(
        making.0.keys(),
        ["b", "c"],
        "a is forgotten, b is still made"
    );
}
