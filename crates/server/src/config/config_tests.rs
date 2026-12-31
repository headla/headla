//! Tests of the configuration as a whole; `vars_tests.rs` sets variables of its own.

use super::*;

#[test]
fn checks_get_their_own_schema_and_cache_keys() {
    let (a, b) = (
        Config::for_check(7, "main", true).unwrap(),
        Config::for_check(7, "setup", false).unwrap(),
    );
    assert_ne!(a.pg_schema, b.pg_schema);
    assert_ne!(a.cache_prefix, b.cache_prefix);
    assert!(a.demo && !b.demo);
    // A place holds the files of one project (issue #1863).
    for place in ["HEADLA_FILES_DIR", "HEADLA_FILES_S3_PREFIX"] {
        let of = |c: &Config| c.files_storage.value(place).map(String::from);
        assert!(of(&a).is_some_and(|p| p.contains("main_7-")), "{place}");
        assert_ne!(of(&a), of(&b), "{place}");
        let again = Config::for_check(7, "main", true).unwrap();
        assert_eq!(
            of(&a),
            of(&again),
            "{place}: a second start finds its files"
        );
    }
}

// Closest test: `checks_get_their_own_schema_and_cache_keys`. It cannot be extended because it builds a configuration
// without the environment; this one reads the environment itself, where `PATH` is always set for a test run by cargo.
#[test]
fn a_variable_is_read_by_its_name_and_is_none_when_it_is_not_set() {
    assert_eq!(vars::var("PATH"), std::env::var("PATH").ok());
    assert!(vars::var("PATH").is_some());
    assert_eq!(vars::var("HEADLA_NO_SUCH_VARIABLE_297"), None);
}

/// Issue #263: with no `HEADLA_PUBLIC_URL`, the address is the one the server listens on (the default port is not assumed);
/// a given address is kept. The closest test, `checks_get_their_own_schema_and_cache_keys`, builds checks, not the address.
#[test]
fn the_public_address_is_the_one_the_server_listens_on_unless_one_is_given() {
    let unset = Config {
        public_url_given: false,
        ..Config::for_check(1, "addr", false).unwrap()
    };
    let at = |c: &Config, host: &str, port: u16| c.clone().listening_at(host, port).public_url;
    assert_eq!(at(&unset, "127.0.0.1", 8820), "http://127.0.0.1:8820");
    assert_eq!(at(&unset, "0.0.0.0", 8800), "http://127.0.0.1:8800");
    assert_eq!(at(&unset, "::1", 8800), "http://[::1]:8800");
    let tls = Config {
        tls_cert: Some("cert.pem".into()),
        ..unset.clone()
    };
    // Issue #433: a default port is left out, as the browser's `location.origin` leaves it out.
    assert_eq!(at(&tls, "127.0.0.1", 443), "https://127.0.0.1");
    assert_eq!(at(&tls, "127.0.0.1", 80), "https://127.0.0.1:80");
    assert_eq!(at(&unset, "cms.example.com", 80), "http://cms.example.com");
    assert_eq!(
        at(&unset, "cms.example.com", 443),
        "http://cms.example.com:443"
    );
    // A host given in brackets is not bracketed twice, and every spelling of the any-address is reached at 127.0.0.1.
    assert_eq!(at(&unset, "[::1]", 8800), "http://[::1]:8800");
    assert_eq!(at(&unset, "0:0:0:0:0:0:0:0", 8800), "http://127.0.0.1:8800");
    assert_eq!(at(&unset, "[::]", 8800), "http://127.0.0.1:8800");
    assert_eq!(at(&unset, "fe80::1", 8800), "http://[fe80::1]:8800");
    let given = Config {
        public_url: "https://cms.example.com".into(),
        public_url_given: true,
        ..unset.clone()
    };
    assert_eq!(at(&given, "127.0.0.1", 8820), "https://cms.example.com");
    assert_eq!(
        default_public_url("http", "127.0.0.1", 8800),
        DEFAULT_PUBLIC_URL
    );
}

#[test]
fn the_configuration_prints_without_the_passwords_in_its_addresses_or_the_demo_password() {
    let cfg = Config {
        database_url: "postgres://u:S3CR3T-sentinel@db.example.com/h".into(),
        redis_url: "redis://:S3CR3T-sentinel@cache.example.com".into(),
        demo_password: Some("S3CR3T-sentinel".into()),
        ..Config::from_env().unwrap()
    };
    for shown in [format!("{cfg:?}"), format!("{cfg:#?}")] {
        assert!(!shown.contains("S3CR3T-sentinel"), "{shown}");
        assert!(
            shown.contains("db.example.com") && shown.contains("[redacted]"),
            "{shown}"
        );
    }
}
