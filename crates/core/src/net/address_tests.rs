//! Tests of the check of a web address an operator gives. The closest tests are those of the allowed websites (`origins_tests.rs`), which
//! share the rules of the host and the port; an origin has no path, and its tests go through a list, so none of them fits.

use super::*;

#[test]
fn an_address_with_a_scheme_a_host_and_perhaps_a_port_and_a_path_is_taken() {
    for good in [
        "https://cms.example.com",
        "HTTPS://CMS.Example.com/",
        "http://127.0.0.1:8800",
        "http://[::1]:8800/cms",
        "https://my_shop.xn--mnchen-3ya.de:8443/a-b/c.d_e~f/%C3%A9",
        "https://example.com/!$&'()*+,;=:@",
    ] {
        assert_eq!(web_address_fault(good), None, "{good}");
    }
}

#[test]
fn any_other_text_is_refused_with_its_reason() {
    for (bad, why) in [
        ("", "does not start with https:// or http://"),
        ("€", "does not start with https:// or http://"),
        ("€€€", "does not start with https:// or http://"),
        ("htt€p://x", "does not start with https:// or http://"),
        ("cms.example.com", "does not start with https:// or http://"),
        ("https:/cms.example.com", "does not start with"),
        ("ftp://cms.example.com", "does not start with"),
        ("https://", "has no host name"),
        ("https:///path", "has no host name"),
        ("https://münchen.de", "has no host name"),
        ("https://two words.example.com", "has no host name"),
        ("https://10.0.0.256", "is not an IPv4 address"),
        ("https://0X7F.1", "is not an IPv4 address"),
        (
            "https://example.com:port",
            "has a port that is not a number",
        ),
        (
            "https://example.com:65536/a",
            "has a port that is not a number",
        ),
        ("https://user:pw@example.com", "has a user name"),
        ("https://user@example.com/a", "has a user name"),
        ("https://example.com?a=b", "has a query or a fragment"),
        ("https://example.com/a?b", "has a query or a fragment"),
        ("https://example.com/#a", "has a query or a fragment"),
        ("https://example.com/a b", "has a path with a character"),
        ("https://example.com/é", "has a path with a character"),
        ("https://example.com/a\n", "has a path with a character"),
        ("https://example.com/<a>", "has a path with a character"),
        // A `%` starts an escape of two hexadecimal digits (RFC 3986 section 2.1).
        ("https://example.com/%zz", "has a path with a character"),
        ("https://example.com/a%", "has a path with a character"),
        ("https://example.com/a%4", "has a path with a character"),
        ("https://example.com/%4g", "has a path with a character"),
        ("https://example.com/%é", "has a path with a character"),
        ("https://example.com/100%/x", "has a path with a character"),
        ("https://example.com/%41/%", "has a path with a character"),
    ] {
        let fault = web_address_fault(bad).unwrap_or("taken");
        assert!(fault.contains(why), "{bad}: {fault}");
    }
}
