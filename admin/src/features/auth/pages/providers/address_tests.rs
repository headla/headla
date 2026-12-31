//! The origin of a redirect address and the warning that compares it with the page (issue #263). The closest test is the
//! provider card's own check, and it renders no page; these are pure functions with no browser.

use super::*;

#[test]
fn the_origin_is_the_part_before_the_path() {
    assert_eq!(
        origin_of("http://127.0.0.1:8820/auth/google/callback"),
        "http://127.0.0.1:8820"
    );
    assert_eq!(
        origin_of("https://cms.example.com"),
        "https://cms.example.com"
    );
    assert_eq!(origin_of("no scheme here"), "no scheme here");
    // Issue #433: a default port is left out, as the browser's `location.origin` leaves it out.
    assert_eq!(
        origin_of("https://127.0.0.1:443/auth/google/callback"),
        "https://127.0.0.1"
    );
    assert_eq!(
        origin_of("HTTP://cms.example.com:80"),
        "HTTP://cms.example.com"
    );
    assert_eq!(
        origin_of("http://cms.example.com:443/x"),
        "http://cms.example.com:443"
    );
}

#[test]
fn a_redirect_at_the_page_origin_is_not_flagged_and_another_origin_is() {
    let page = "http://127.0.0.1:8820";
    assert!(!differs(page, "http://127.0.0.1:8820/auth/google/callback"));
    assert!(!differs(
        "http://127.0.0.1:8820/",
        "HTTP://127.0.0.1:8820/auth/x/callback"
    ));
    // The port is part of the origin: the 8800 of the old default is flagged on a server at 8820.
    assert!(differs(page, "http://127.0.0.1:8800/auth/google/callback"));
    assert!(differs(page, "https://127.0.0.1:8820/auth/google/callback"));
    assert!(differs(
        "http://localhost:8820",
        "http://127.0.0.1:8820/auth/google/callback"
    ));
    // Issue #433: an explicit default port is the same origin as none.
    assert!(!differs(
        "https://127.0.0.1",
        "https://127.0.0.1:443/auth/google/callback"
    ));
    assert!(!differs(
        "http://cms.example.com:80",
        "http://cms.example.com/auth/google/callback"
    ));
    assert!(differs(
        "https://cms.example.com",
        "https://cms.example.com:8443/auth/google/callback"
    ));
}

#[test]
fn without_a_page_origin_nothing_is_flagged() {
    assert!(!differs("", "http://127.0.0.1:8800/auth/google/callback"));
}

/// Issue #263: the redirect address breaks only after a slash, so a word of it (`callback`) is never split at phone width. The closest
/// test is `the_origin_is_the_part_before_the_path` (it cuts the same kind of address, but at the origin, not at the slashes); it cannot
/// be extended to the pieces, which are a different result.
#[test]
fn the_address_is_cut_into_pieces_that_end_at_a_slash() {
    assert_eq!(
        segments("http://127.0.0.1:8820/auth/google/callback"),
        vec!["http://", "127.0.0.1:8820/", "auth/", "google/", "callback"]
    );
    assert_eq!(
        segments("https://cms.example.com"),
        vec!["https://", "cms.example.com"]
    );
    assert!(segments("").is_empty());
}
