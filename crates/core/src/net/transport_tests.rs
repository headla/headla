//! Tests of the plain-connection policy: this machine, the allow list and each service.

use super::*;

fn none() -> Allowed {
    Allowed::default()
}

#[test]
fn this_machine_is_loopback_a_unix_socket_or_localhost() {
    for local in [
        "localhost",
        "LocalHost",
        "127.0.0.1",
        "127.9.9.9",
        "::1",
        "[::1]",
        "/var/run/postgresql",
        "%2Fvar%2Frun",
        "",
        "app.localhost",
        "::ffff:127.0.0.1",
    ] {
        assert!(is_local_host(local), "{local}");
    }
    for remote in [
        "db.example.com",
        "10.0.0.5",
        "192.168.1.2",
        "0.0.0.0",
        "localhost.example.com",
        "2001:db8::1",
    ] {
        assert!(!is_local_host(remote), "{remote}");
    }
}

#[test]
fn the_allow_list_names_services_and_hosts() {
    let a = Allowed::parse("redis, DB.example.com  smtp");
    assert!(a.names("redis", "anything") && a.names("smtp", "x"));
    assert!(a.names("postgres", "db.example.com") && a.names("redis", "[db.example.com]"));
    assert!(!a.names("postgres", "other.example.com") && !a.names("links", "x"));
    assert!(!none().names("redis", "cache"));
    // An IPv6 address is the same machine with and without its brackets, on both sides.
    for entry in ["2001:db8::1", "[2001:DB8::1]"] {
        let a = Allowed::parse(entry);
        assert!(a.names("postgres", "2001:db8::1") && a.names("listen", "[2001:db8::1]"));
        assert!(!a.names("postgres", "2001:db8::2"), "{entry}");
    }
}

#[test]
fn redis_without_tls_to_another_machine_is_refused_unless_named() {
    assert_eq!(redis_check("redis://127.0.0.1:6379", &none()), Ok(None));
    assert!(redis_check("redis://:pw@cache.example.com:6379", &Allowed::parse("x")).is_err());
    assert_eq!(
        redis_check("rediss://:pw@cache.example.com:6380", &none()),
        Ok(None)
    );
    let why = redis_check("redis://:pw@cache.example.com:6379", &none()).unwrap_err();
    assert!(
        why.contains("cache.example.com") && why.contains("`redis`"),
        "{why}"
    );
    assert!(matches!(
        redis_check("redis://cache.example.com", &Allowed::parse("redis")),
        Ok(Some(_))
    ));
}

#[test]
fn the_breach_service_over_plain_http_to_another_machine_is_refused_unless_named() {
    assert_eq!(
        pwned_check("https://api.pwnedpasswords.com", &none()),
        Ok(None)
    );
    assert_eq!(pwned_check("http://127.0.0.1:9999", &none()), Ok(None));
    assert_eq!(pwned_check("", &none()), Ok(None));
    // Issue #1237: a 3-byte text, a 9-byte one (`€€€` panicked at byte 7 before) and an empty one are "not plain http", never a panic.
    for odd in ["htt€p://x", "€", "€€€", ""] {
        assert_eq!(pwned_check(odd, &none()), Ok(None), "{odd}");
    }
    let why = pwned_check("http://mirror.example.com", &none()).unwrap_err();
    assert!(
        why.contains("`pwned`") && why.contains("mirror.example.com"),
        "{why}"
    );
    assert!(matches!(
        pwned_check("http://mirror.example.com", &Allowed::parse("pwned")),
        Ok(Some(_))
    ));
}

#[test]
fn smtp_security_none_to_another_machine_is_refused_unless_named() {
    assert_eq!(
        smtp_check("mail.example.com", "starttls", &none()),
        Ok(None)
    );
    assert_eq!(smtp_check("mail.example.com", "tls", &none()), Ok(None));
    assert_eq!(smtp_check("localhost", "none", &none()), Ok(None));
    let why = smtp_check("mail.example.com", "none", &none()).unwrap_err();
    assert!(
        why.contains("mail.example.com") && why.contains("`smtp`"),
        "{why}"
    );
    assert!(matches!(
        smtp_check(
            "mail.example.com",
            "none",
            &Allowed::parse("mail.example.com")
        ),
        Ok(Some(_))
    ));
}

#[test]
fn a_plain_public_address_on_another_machine_cannot_carry_links() {
    assert!(links_problem("http://127.0.0.1:8800", true, &none()).is_none());
    assert!(links_problem("http://localhost:8800/", true, &none()).is_none());
    assert!(links_problem("https://cms.example.com", true, &none()).is_none());
    let why = links_problem("http://cms.example.com", true, &none()).unwrap_or_default();
    assert!(
        why.contains("cms.example.com") && why.contains("https://"),
        "{why}"
    );
    assert!(links_problem("HTTP://cms.example.com", true, &none()).is_some());
    for odd in ["htt€p://x", "€", "€€€", ""] {
        assert!(links_problem(odd, true, &none()).is_none(), "{odd}");
    }
    assert!(links_problem("http://cms.example.com", true, &Allowed::parse("links")).is_none());
    // Issue #433: with HEADLA_PUBLIC_URL unset, the warning names the address the server derived and asks for the variable.
    let derived = links_problem("http://192.168.1.5:8800", false, &none()).unwrap_or_default();
    assert!(
        !derived.contains("HEADLA_PUBLIC_URL is http")
            && derived.contains("http://192.168.1.5:8800"),
        "{derived}"
    );
    assert!(
        derived.contains("not set") && derived.contains("Set HEADLA_PUBLIC_URL"),
        "{derived}"
    );
}

#[test]
fn a_public_listener_needs_a_certificate_or_a_trusted_proxy_or_a_word_from_the_operator() {
    // This machine only: nothing leaves it.
    for local in ["127.0.0.1", "localhost", "::1", "[::1]", "127.8.8.8"] {
        assert_eq!(listen_check(local, false, &none()), Ok(None), "{local}");
    }
    // Other machines can reach these: refused without TLS or a proxy.
    for public in [
        "0.0.0.0",
        "::",
        "192.168.1.20",
        "10.0.0.5",
        "cms.example.com",
    ] {
        let why = listen_check(public, false, &none()).unwrap_err();
        for want in [
            public,
            "HEADLA_TLS_CERT",
            "HEADLA_TRUSTED_PROXIES",
            "HEADLA_ALLOW_PLAINTEXT",
            "`listen`",
            "docs/connections.md",
        ] {
            assert!(why.contains(want), "{want} missing in {why}");
        }
        // A certificate or a trusted proxy is `secured`: no word needed, no warning.
        assert_eq!(listen_check(public, true, &none()), Ok(None), "{public}");
        // Naming another service changes nothing; `listen` or the address allows it, with a warning.
        assert!(listen_check(public, false, &Allowed::parse("postgres, redis, smtp")).is_err());
        for allow in ["listen", public, "LISTEN"] {
            let allowed = listen_check(public, false, &Allowed::parse(allow));
            assert!(
                matches!(&allowed, Ok(Some(w)) if w.contains("without TLS") && w.contains(public)),
                "{allow}: {allowed:?}"
            );
        }
    }
}

#[test]
fn the_log_export_over_plain_http_to_another_machine_is_refused_unless_named() {
    assert_eq!(
        export_check("https://logs.example.com/in", &none()),
        Ok(None)
    );
    assert_eq!(export_check("http://127.0.0.1:9000/in", &none()), Ok(None));
    assert_eq!(export_check("", &none()), Ok(None));
    let why = export_check("http://logs.example.com/in", &none()).unwrap_err();
    assert!(
        why.contains("`export`")
            && why.contains("logs.example.com")
            && why.contains("HEADLA_LOG_EXPORT_URL"),
        "{why}"
    );
    for allow in ["export", "logs.example.com"] {
        assert!(
            matches!(
                export_check("http://logs.example.com/in", &Allowed::parse(allow)),
                Ok(Some(_))
            ),
            "{allow}"
        );
    }
}
