//! Tests of the plain-connection policy for PostgreSQL.

use super::*;

fn none() -> Allowed {
    Allowed::default()
}

/// The value of query parameter `name` in `url`, for the addresses of these tests, which name each parameter once.
fn query_param<'a>(url: &'a str, name: &str) -> Option<&'a str> {
    let mut parameters = url.split_once('?')?.1.split('&');
    parameters.find_map(|p| p.strip_prefix(name)?.strip_prefix('='))
}

/// The answer for `url` when its connections reach the host and use the mode it names.
fn postgres_url(url: &str, allowed: &Allowed) -> Result<(String, Option<String>), String> {
    let host = query_param(url, "host").map_or_else(|| host_of(url), str::to_string);
    super::postgres_url(url, &host, query_param(url, "sslmode"), allowed)
}

/// Issue #1722: the machine that is reached decides, not the host that the address names. The tests below are about addresses whose host
/// is that machine.
#[test]
fn the_machine_that_is_reached_decides_not_the_host_of_the_address() {
    let url = "postgres://u@localhost/h?hostaddr=10.0.0.5";
    let strong = format!("{url}&sslmode=verify-full");
    let machine = "10.0.0.5";
    assert_eq!(
        super::postgres_url(url, machine, None, &none()),
        Ok((strong, None))
    );
    let plain = format!("{url}&sslmode=disable");
    let why = super::postgres_url(&plain, machine, Some("disable"), &none()).unwrap_err();
    assert!(why.contains(machine) && !why.contains("localhost"), "{why}");
    // The operator names the machine; the name in the address allows nothing.
    let by_name = Allowed::parse("localhost");
    assert!(super::postgres_url(&plain, machine, Some("disable"), &by_name).is_err());
    let allowed = super::postgres_url(&plain, machine, Some("disable"), &Allowed::parse(machine));
    assert!(matches!(&allowed, Ok((u, Some(w))) if *u == plain && w.contains(machine)));
}

#[test]
fn a_local_database_is_left_alone_and_a_remote_one_gets_verify_full() {
    let local = "postgres://postgres@localhost:5432/headla";
    assert_eq!(postgres_url(local, &none()), Ok((local.to_string(), None)));
    let socket = "postgres://u@/headla?host=/var/run/postgresql";
    assert_eq!(
        postgres_url(socket, &none()),
        Ok((socket.to_string(), None))
    );
    let remote = postgres_url("postgres://u:pw@db.example.com:5432/headla", &none());
    assert_eq!(
        remote,
        Ok((
            "postgres://u:pw@db.example.com:5432/headla?sslmode=verify-full".to_string(),
            None
        ))
    );
    let with_query = postgres_url(
        "postgres://u@db.example.com/headla?application_name=x",
        &none(),
    );
    assert_eq!(
        with_query.map(|r| r.0),
        Ok("postgres://u@db.example.com/headla?application_name=x&sslmode=verify-full".to_string())
    );
    // Issue #1761: the driver reads nothing after a `#`, so a mode written there would do nothing.
    for (address, used) in [
        ("h#x", "h?sslmode=verify-full"),
        ("h#?a=b", "h?sslmode=verify-full"),
        ("h?a=b#x", "h?a=b&sslmode=verify-full"),
    ] {
        let start = "postgres://u@db.example.com/";
        let strong = postgres_url(&format!("{start}{address}"), &none());
        assert_eq!(strong, Ok((format!("{start}{used}"), None)));
    }
}

#[test]
fn a_remote_database_that_may_be_plain_is_refused_unless_named() {
    for mode in ["disable", "allow", "prefer"] {
        let url = format!("postgres://u@db.example.com/h?sslmode={mode}");
        let why = postgres_url(&url, &none()).unwrap_err();
        assert!(
            why.contains("db.example.com")
                && why.contains("HEADLA_ALLOW_PLAINTEXT")
                && why.contains(mode),
            "{why}"
        );
        let named = postgres_url(&url, &Allowed::parse("db.example.com"));
        assert!(matches!(named, Ok((u, Some(_))) if u == url), "{mode}");
    }
    let default_allowed =
        postgres_url("postgres://u@db.example.com/h", &Allowed::parse("postgres"));
    assert!(matches!(default_allowed, Ok((u, Some(_))) if u == "postgres://u@db.example.com/h"));
    for fine in ["verify-full", "verify-ca"] {
        let url = format!("postgres://u@db.example.com/h?sslmode={fine}");
        assert_eq!(postgres_url(&url, &none()), Ok((url, None)));
    }
}

#[test]
fn require_to_another_machine_is_refused_because_it_does_not_check_the_certificate() {
    let url = "postgres://u:pw@db.example.com/h?sslmode=require";
    let why = postgres_url(url, &none()).unwrap_err();
    for want in [
        "db.example.com",
        "sslmode=require",
        "certificate",
        "verify-full",
        "DATABASE_CA_FILE",
        "HEADLA_ALLOW_PLAINTEXT",
        "`postgres`",
    ] {
        assert!(why.contains(want), "{want} missing in {why}");
    }
    assert!(
        !why.contains("pw"),
        "the password is not in the message: {why}"
    );
    // Naming something else changes nothing.
    assert!(postgres_url(url, &Allowed::parse("redis, smtp")).is_err());
    // The service or the host allows it, with a warning that says why it is weak.
    for allow in ["postgres", "db.example.com", "DB.Example.com"] {
        let allowed = postgres_url(url, &Allowed::parse(allow));
        assert!(
            matches!(&allowed, Ok((u, Some(w))) if u == url && w.contains("certificate") && w.contains("verify-full")),
            "{allow}: {allowed:?}"
        );
    }
    // This machine is exempt, whatever the mode; the strong modes need no allowance.
    for local in ["localhost", "127.0.0.1", "[::1]"] {
        let url = format!("postgres://u@{local}/h?sslmode=require");
        assert_eq!(postgres_url(&url, &none()), Ok((url, None)), "{local}");
    }
    for fine in ["verify-full", "verify-ca"] {
        let url = format!("postgres://u@db.example.com/h?sslmode={fine}");
        assert_eq!(postgres_url(&url, &none()), Ok((url, None)));
    }
    let socket = "postgres:///h?host=/var/run/postgresql&sslmode=require";
    assert_eq!(
        postgres_url(socket, &none()),
        Ok((socket.to_string(), None))
    );
}
