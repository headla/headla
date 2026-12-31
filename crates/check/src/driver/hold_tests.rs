//! Tests of the probe that proves a hold is in force (issue #1996).
//!
//! Closest existing test: `reload_tests::an_address_is_opened_again_until_the_document_began_after_the_start`, the nearest driver test
//! with no browser. It scripts a reload, not the address of a request, so it cannot be extended.

use super::*;

#[test]
fn the_probe_ends_with_the_held_address_so_the_hold_catches_it() {
    for call in ["/auth/refresh", "/items/articles", "/users/me"] {
        assert!(probe_url(call).ends_with(call), "{call}");
        assert!(is_probe(&probe_url(call)), "{call}");
    }
}

#[test]
fn a_request_of_the_page_is_no_probe() {
    assert!(!is_probe("http://127.0.0.1:8055/auth/refresh"));
    assert!(!is_probe("http://127.0.0.1:8055/items/articles"));
    assert!(is_probe("http://127.0.0.1:8055/_hold-probe/auth/refresh"));
}
