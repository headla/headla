//! Tests of the list of websites that may read the API. The closest tests are those of the trusted proxies
//! (`proxies_tests.rs`), a list of addresses and ranges; an origin has a scheme and a port and no range, so none of them fits.

use super::*;

/// What `text` allows, as a list.
fn listed(text: &str) -> Vec<String> {
    match AllowedOrigins::parse(text) {
        Ok(AllowedOrigins::Listed(origins)) => origins,
        other => panic!("{text}: {other:?}"),
    }
}

#[test]
fn nothing_is_every_website_and_none_is_no_website() {
    for unset in ["", "  "] {
        assert_eq!(AllowedOrigins::parse(unset), Ok(AllowedOrigins::Every));
    }
    assert_eq!(AllowedOrigins::default(), AllowedOrigins::Every);
    for none in ["none", " None "] {
        assert!(listed(none).is_empty(), "{none}");
    }
}

#[test]
fn origins_are_kept_as_a_browser_writes_them() {
    assert_eq!(
        listed("https://www.example.com, http://localhost:3000,https://10.0.0.5:8443"),
        [
            "https://www.example.com",
            "http://localhost:3000",
            "https://10.0.0.5:8443"
        ]
    );
    // A browser writes small letters, no default port and the short form of an IPv6 address.
    for (written, sent) in [
        ("HTTPS://WWW.Example.com", "https://www.example.com"),
        ("https://example.com:443", "https://example.com"),
        ("http://example.com:80", "http://example.com"),
        ("https://example.com:80", "https://example.com:80"),
        ("http://example.com:443", "http://example.com:443"),
        ("http://[0:0:0:0:0:0:0:1]:3000", "http://[::1]:3000"),
        ("https://[2001:DB8::1]", "https://[2001:db8::1]"),
        // An IPv4 address inside an IPv6 one: a browser writes it in hexadecimal digits.
        ("http://[::ffff:10.0.0.5]", "http://[::ffff:a00:5]"),
        ("http://[::FFFF:a00:5]:3000", "http://[::ffff:a00:5]:3000"),
        (
            "https://my_shop.xn--mnchen-3ya.de",
            "https://my_shop.xn--mnchen-3ya.de",
        ),
    ] {
        assert_eq!(listed(written), [sent], "{written}");
    }
}

/// Every entry is refused, by its own text and for a reason that holds `why`.
fn assert_refused(cases: &[(&str, &str)]) {
    for &(bad, why) in cases {
        let refused = AllowedOrigins::parse(&format!("https://good.example.com, {bad}"));
        let Err(message) = refused else {
            panic!("{bad} was taken: {refused:?}");
        };
        assert!(message.starts_with(&format!("\"{bad}\"")), "{message}");
        assert!(
            message.contains(why),
            "{bad} is refused for its {why}: {message}"
        );
        assert!(!message.contains("good.example.com"), "{message}");
    }
}

#[test]
fn an_entry_that_is_not_an_origin_is_refused_by_name() {
    assert_refused(&[
        ("www.example.com", "scheme"),
        ("*", "scheme"),
        ("null", "scheme"),
        ("none", "scheme"),
        ("ftp://example.com", "https://"),
        ("https://example.com/", "path"),
        ("https://example.com/shop", "path"),
        ("https://example.com?x=1", "path"),
        ("https://example.com#top", "path"),
        ("https://", "host"),
        ("https://:8443", "host"),
        ("https://*.example.com", "host"),
        ("https://münchen.de", "host"),
        ("https://me@example.com", "host"),
        ("https://a.example.com https://b.example.com", "path"),
        ("https://[::1", "host"),
        ("https://[nonsense]", "host"),
        ("https://[::1]3000", "port"),
        ("https://example.com:", "port"),
        ("https://example.com:+80", "port"),
        ("https://example.com:99999", "port"),
    ]);
    // Names that only look like numbers stay fine: a hex-looking label that is not the last, or a letter in it.
    assert_eq!(
        listed("https://0x7f.example.com, https://a.0xg, https://example.com."),
        [
            "https://0x7f.example.com",
            "https://a.0xg",
            "https://example.com."
        ]
    );
    // A comma with nothing after it is a list somebody did not finish.
    for unfinished in ["https://good.example.com,", ","] {
        assert!(AllowedOrigins::parse(unfinished).is_err(), "{unfinished}");
    }
}

/// Closest test: `an_entry_that_is_not_an_origin_is_refused_by_name` (same loop, shared through `assert_refused`); it
/// is split off only because clippy limits a test function to 60 lines.
#[test]
fn a_host_that_a_browser_reads_as_a_number_must_be_four_plain_numbers() {
    const FOUR: &str = "four numbers from 0 to 255 without leading zeros";
    assert_refused(&[
        ("https://10.0.5", FOUR),
        ("https://010.0.0.5", FOUR),
        ("https://10.0.0.999", FOUR),
        ("https://0x7f000001", FOUR),
        ("https://10.0.0.0x5", FOUR),
        ("https://0xa000005", FOUR),
        ("https://example.0x", FOUR),
        ("https://10.0.0.5.", FOUR),
        ("https://10.0.5.", FOUR),
        ("https://10.0.0.999.", FOUR),
    ]);
}
