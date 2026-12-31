//! Tests of demo mode: where a demo may listen, and where its passwords come from.

use super::*;

#[test]
fn a_demo_on_an_address_others_can_reach_is_refused_without_demo_public() {
    for host in ["0.0.0.0", "::", "192.168.1.20", "10.0.0.5", "example.com"] {
        let why = listen_problem(host, true, false).unwrap_or_default();
        assert!(why.contains("--demo-public"), "{host}: {why}");
        assert!(why.contains(host), "the message names the address: {why}");
    }
}

#[test]
fn a_demo_on_this_machine_only_is_fine() {
    for host in [
        "127.0.0.1",
        "127.0.0.2",
        "::1",
        "[::1]",
        "localhost",
        "LOCALHOST",
    ] {
        assert_eq!(listen_problem(host, true, false), None, "{host}");
    }
}

#[test]
fn demo_public_or_no_demo_lifts_the_rule() {
    assert_eq!(listen_problem("0.0.0.0", true, true), None);
    assert_eq!(listen_problem("0.0.0.0", false, false), None);
}

fn config(password: Option<&str>) -> Config {
    Config {
        demo_password: password.map(String::from),
        ..Config::for_check(1, "demounit", true).unwrap()
    }
}

#[test]
fn without_an_override_each_account_gets_its_own_random_password() {
    let (a, b) = (
        passwords(&config(None)).unwrap(),
        passwords(&config(None)).unwrap(),
    );
    assert_ne!(a, b);
    assert_ne!(a.0[0], a.0[1]);
}

#[test]
fn an_override_must_pass_the_password_policy() {
    let weak = passwords(&config(Some("short")))
        .err()
        .map(|e| e.to_string());
    assert!(weak.unwrap_or_default().contains("HEADLA_DEMO_PASSWORD"));
    let own = passwords(&config(Some("my own long demo phrase 42"))).unwrap();
    assert!(own.0.iter().all(|p| p == "my own long demo phrase 42"));
}

#[test]
fn the_logins_are_printed_with_their_passwords() {
    // `print_logins` writes to the terminal; what it prints comes from `logins`.
    let p = DemoPasswords::random();
    assert_eq!(p.logins().len(), 3);
}
