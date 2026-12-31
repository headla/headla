//! The refresh and flow cookies: their names, attributes and the cross-site checks (issues #58, #263, #433).

use super::*;

fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
    let mut h = HeaderMap::new();
    for (k, v) in pairs {
        if let (Ok(name), Ok(value)) = (
            header::HeaderName::from_bytes(k.as_bytes()),
            header::HeaderValue::from_str(v),
        ) {
            h.append(name, value);
        }
    }
    h
}

#[test]
fn the_cookie_has_every_attribute_the_cheat_sheet_asks_for() {
    // OWASP Session Management Cheat Sheet: Secure, HttpOnly, SameSite=Strict, __Host- prefix.
    let c = set(HOST_COOKIE, "abc", Some(3600));
    assert_eq!(
        c,
        "__Host-headla_refresh=abc; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=3600"
    );
    for needed in [
        "__Host-",
        "; Secure",
        "; HttpOnly",
        "; SameSite=Strict",
        "; Path=/",
    ] {
        assert!(c.contains(needed), "{needed}");
    }
    // The prefix forbids a Domain attribute and any other path.
    assert!(!c.contains("Domain"));
    assert!(
        !set(HOST_COOKIE, "abc", None).contains("Max-Age"),
        "a session cookie has no lifetime"
    );
    let gone = clear(HOST_COOKIE);
    assert!(gone.contains("Max-Age=0") && gone.starts_with("__Host-headla_refresh=;"));
    // Plain http (issue #263): the same attributes without `Secure`, which WebKit refuses from plain http.
    assert_eq!(
        set(PLAIN_COOKIE, "abc", Some(3600)),
        "headla_refresh=abc; Path=/; HttpOnly; SameSite=Strict; Max-Age=3600"
    );
    assert!(!clear(PLAIN_COOKIE).contains("Secure"));
    assert!(flow_set(flow_name("http://127.0.0.1:8800"), "s", 60)
        .starts_with("headla_flow=s; Path=/; HttpOnly; SameSite=Lax"));
    assert!(flow_set(flow_name("https://cms.example.com"), "s", 60)
        .contains("; Secure; HttpOnly; SameSite=Lax"));
}

#[test]
fn the_cookie_is_read_from_among_others() {
    let h = headers(&[("cookie", "a=1; __Host-headla_refresh=tok123; b=2")]);
    assert_eq!(read(&h, HOST_COOKIE).as_deref(), Some("tok123"));
    assert_eq!(
        read(&headers(&[("cookie", "headla_refresh=tok")]), HOST_COOKIE),
        None,
        "a planted cookie without the prefix is not read where the prefix is used"
    );
    assert_eq!(
        read(
            &headers(&[("cookie", "__Host-headla_refresh=")]),
            HOST_COOKIE
        ),
        None
    );
    assert_eq!(read(&HeaderMap::new(), HOST_COOKIE), None);
}

#[test]
fn the_prefix_is_used_over_https_and_only_then() {
    assert_eq!(name("https://cms.example.com"), HOST_COOKIE);
    assert_eq!(name("HTTPS://cms.example.com/"), HOST_COOKIE);
    assert_eq!(name("http://127.0.0.1:8800"), PLAIN_COOKIE);
    assert_eq!(name(""), PLAIN_COOKIE);
    let h = headers(&[("cookie", "__Host-headla_refresh=x; headla_refresh=y")]);
    assert_eq!(read(&h, PLAIN_COOKIE).as_deref(), Some("y"));
    // Issue #433: an http:// address on another machine (behind a TLS proxy) keeps `Secure`; only this machine drops it.
    // A non-ASCII host whose character straddles byte 8 must not panic on the scheme check (review of #433).
    for proxied in [
        "http://cms.example.com",
        "http://10.0.0.5:8800",
        "http://ü.example",
    ] {
        assert!(
            set(name(proxied), "a", None).contains("; Secure; "),
            "{proxied}"
        );
        assert!(clear(name(proxied)).contains("; Secure; "), "{proxied}");
        assert!(
            flow_set(flow_name(proxied), "s", 60).contains("; Secure; "),
            "{proxied}"
        );
        assert!(
            flow_clear(flow_name(proxied)).contains("; Secure; "),
            "{proxied}"
        );
        assert!(set(name(proxied), "a", None).starts_with("headla_refresh=a;"));
    }
    for local in [
        "http://localhost:8800",
        "http://[::1]:8800",
        "http://127.0.0.1",
    ] {
        assert!(!set(name(local), "a", None).contains("Secure"), "{local}");
        assert!(
            !flow_set(flow_name(local), "s", 60).contains("Secure"),
            "{local}"
        );
    }
}

#[test]
fn a_cookie_request_needs_the_custom_header() {
    assert!(check_csrf(&headers(&[])).is_err());
    assert!(check_csrf(&headers(&[("x-headla-csrf", "")])).is_err());
    assert!(check_csrf(&headers(&[("x-headla-csrf", "1")])).is_ok());
}

#[test]
fn a_browser_that_names_another_origin_is_refused() {
    let ok = [("x-headla-csrf", "1"), ("host", "cms.example.com")];
    let with = |extra: &[(&str, &str)]| headers(&[ok.as_slice(), extra].concat());
    assert!(check_csrf(&with(&[("sec-fetch-site", "same-origin")])).is_ok());
    assert!(check_csrf(&with(&[("origin", "https://cms.example.com")])).is_ok());
    assert!(from_own_page(&headers(&[])).is_ok(), "a program");
    for bad in [
        ("sec-fetch-site", "cross-site"),
        ("sec-fetch-site", "same-site"),
        ("origin", "https://evil.example"),
        ("origin", "https://cms.example.com.evil.example"),
        ("origin", "null"),
    ] {
        assert!(check_csrf(&with(&[bad])).is_err(), "{bad:?}");
        // The part of the check that needs no custom header (the first set-up, issue #1862).
        let host = ("host", "cms.example.com");
        assert!(from_own_page(&headers(&[host, bad])).is_err(), "{bad:?}");
    }
}
