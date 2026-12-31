//! Tests of the host names that can be the server's own. The closest tests are those of the allowed websites (`origins_tests.rs`), which
//! share the reading of a host and a port; they judge a list of an operator, not the name a request came to.

use super::*;

const PUBLIC: &str = "https://CMS.example.com:8443/admin";

#[test]
fn an_address_localhost_and_the_public_name_are_the_servers_own() {
    for own in [
        "localhost",
        "LocalHost:8800",
        "127.0.0.1:8800",
        "10.0.0.5",
        "[::1]:8800",
        "[2001:db8::7]",
        "cms.example.com",
        "cms.EXAMPLE.com:8800",
    ] {
        assert!(is_own_host(own, PUBLIC), "{own}");
    }
}

#[test]
fn every_other_name_is_not() {
    for foreign in [
        "",
        ":8800",
        "evil.example:8800",
        "localhost.evil.example",
        "evil.localhost",
        "127.0.0.1.evil.example",
        "cms.example.com.evil.example",
        "evil-cms.example.com",
        "example.com",
        "[evil.example]",
        "[::1].evil.example",
        "evil.example,localhost",
        "localhost@evil.example",
        "cms.example.com:port",
    ] {
        assert!(!is_own_host(foreign, PUBLIC), "{foreign}");
    }
    // Without a public name only an address and `localhost` are left.
    for public in ["http://127.0.0.1:8800", ""] {
        assert!(!is_own_host("cms.example.com", public), "{public}");
        assert!(!is_own_host("", public), "{public}");
    }
}
