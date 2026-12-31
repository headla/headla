//! The weights a client gives a media type. Closest existing tests: `accepts` in `files/transform_tests.rs`, which only says whether a
//! picture format is refused, and `negotiate` in `i18n/i18n_tests.rs`, which picks a language; neither gives a weight to compare.

use super::*;

#[test]
fn a_named_type_has_the_weight_the_client_gives_it() {
    let html = |accept: &str| weight_of(accept, "text/html");
    assert_eq!(html("text/html"), 1.0);
    assert_eq!(html("application/json, Text/HTML ; q=0.4"), 0.4);
    assert_eq!(html("text/html;level=1;Q=0.25"), 0.25);
    assert_eq!(html("text/html;q=0.2, text/html;level=1;q=0.7"), 0.7);
}

#[test]
fn a_type_that_is_not_named_refused_or_badly_weighted_has_none() {
    for accept in [
        "",
        "*/*",
        "text/*",
        "text/html5",
        "application/xhtml+xml, */*;q=0.8",
        "text/html;q=0",
        "text/html;q=0.000",
        "text/html;q=2",
        "text/html;q=1.5",
        "text/html;q=0.1234",
        "text/html;q=NaN",
        "text/html;q=",
    ] {
        assert_eq!(weight_of(accept, "text/html"), 0.0, "{accept}");
    }
}
