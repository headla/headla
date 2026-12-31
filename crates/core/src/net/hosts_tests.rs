//! Which hosts the list of the operator covers. Closest existing test: `a_link_local_an_unspecified_and_a_multicast_address_are_never_called`
//! of `outbound_tests.rs`, which judges the IP that a call would go to, not the name that is called.

use super::*;

fn may(list: &str, host: &str) -> bool {
    let hosts = OutboundHosts::parse(list).unwrap_or_else(|why| panic!("{why}"));
    hosts.check(host).is_ok()
}

#[test]
fn without_a_list_every_host_may_be_called() {
    for nothing in ["", "  \n"] {
        assert_eq!(OutboundHosts::parse(nothing), Ok(OutboundHosts::Every));
        assert!(may(nothing, "hooks.example.com"));
    }
    assert_eq!(OutboundHosts::default(), OutboundHosts::Every);
}

#[test]
fn a_listed_host_is_covered_in_every_spelling_and_no_other_host_is() {
    let list = "Hooks.Example.com, idp.example.org.,10.0.0.5,[fd00::0:1]";
    for good in [
        "hooks.example.com",
        "HOOKS.example.com",
        "hooks.example.com.",
        "idp.example.org",
        "10.0.0.5",
        "[::ffff:10.0.0.5]",
        "fd00::1",
        "[fd00:0::1]",
    ] {
        assert!(may(list, good), "{good}");
    }
    for bad in [
        "example.com",
        "a.hooks.example.com",
        "hooks.example.com.evil.test",
        "evilhooks.example.com",
        "10.0.0.50",
        "fd00::2",
        "localhost",
        "",
    ] {
        assert!(!may(list, bad), "{bad}");
    }
}

#[test]
fn a_star_covers_the_names_below_a_host_and_not_the_host_nor_a_name_that_only_looks_like_it() {
    for good in ["hooks.example.com", "a.b.example.com", "HOOKS.EXAMPLE.COM."] {
        assert!(may("*.example.com", good), "{good}");
    }
    for bad in [
        "example.com",
        ".example.com",
        "example.com.evil.test",
        "hooks.example.com.evil.test",
        "evilexample.com",
    ] {
        assert!(!may("*.example.com", bad), "{bad}");
    }
}

#[test]
fn an_entry_that_is_not_a_host_is_refused_by_name() {
    for bad in [
        "https://hooks.example.com",
        "hooks.example.com:443",
        "hooks.example.com/build",
        "*",
        "*.",
        "*.*.example.com",
        "hooks.*.com",
        "*.10.0.0.5",
        "*.0.0.5",
        "010.0.0.5",
        "a..example.com",
        "two words",
        "b\u{fc}cher.example",
    ] {
        let why = OutboundHosts::parse(&format!("ok.example.com,{bad}"));
        let why = why.expect_err(bad);
        assert!(why.contains(&format!("\"{bad}\"")), "{why}");
    }
    // A comma too many is a list that somebody did not finish.
    assert!(OutboundHosts::parse("hooks.example.com,").is_err());
}

#[test]
fn the_host_of_an_address_is_judged_and_the_refusal_names_it() {
    let hosts = OutboundHosts::parse("hooks.example.com").expect("a list");
    assert_eq!(
        hosts.check_url("https://hooks.example.com:8443/build?a=b"),
        Ok(())
    );
    let refused = hosts.check_url("https://evil.test#@hooks.example.com");
    let why = refused.expect_err("another host").to_string();
    assert!(
        why.contains("\"evil.test\"") && why.contains("operator"),
        "{why}"
    );
    let long = hosts.check(&"a".repeat(3000)).expect_err("not listed");
    assert!(long.to_string().chars().count() < 250, "the host is cut");
}

#[test]
fn what_a_variable_of_its_own_names_is_the_only_host_of_its_client() {
    let store = OutboundHosts::only("https://Store.example.com:9000");
    assert_eq!(store.check("store.example.com"), Ok(()));
    assert!(store.check("other.example.com").is_err());
    let local = OutboundHosts::only("http://[::1]:9000/x");
    assert_eq!(local.check("[::1]"), Ok(()));
}
