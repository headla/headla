//! Tests of a network: what an entry means and which addresses it holds.
//!
//! The closest test is `addresses_and_ranges_are_read_and_a_bad_entry_is_named` in `proxies_tests.rs`: it reads a whole list of
//! proxies and only asks whether one of them matches, so it cannot show the edge of one network. It stays as it is, as the proof
//! that the proxies behave as before.

use super::*;

/// An entry, an address it holds and an address it does not hold.
const NETWORKS: [(&str, &str, &str); 14] = [
    ("0.0.0.0/0", "8.8.8.8", "2001:db8::1"),
    ("0.0.0.0/1", "127.255.255.255", "128.0.0.0"),
    ("203.0.113.0/24", "203.0.113.255", "203.0.114.0"),
    ("203.0.113.77/24", "203.0.113.1", "203.0.112.255"),
    ("203.0.113.9/32", "203.0.113.9", "203.0.113.8"),
    ("203.0.113.9", "203.0.113.9", "203.0.113.10"),
    ("::/0", "2001:db8::1", "8.8.8.8"),
    (
        "2001:db8:0:1::/64",
        "2001:db8:0:1:ffff::1",
        "2001:db8:0:2::",
    ),
    ("2001:db8::7/128", "2001:db8::7", "2001:db8::6"),
    ("2001:db8::7", "2001:db8::7", "2001:db8::8"),
    ("203.0.113.0/24", "::ffff:203.0.113.5", "::ffff:203.0.114.5"),
    ("::ffff:203.0.113.0/24", "203.0.113.5", "203.0.114.5"),
    ("::ffff:203.0.113.9", "203.0.113.9", "::203.0.113.9"),
    (" 203.0.113.0 / 24 ", "203.0.113.5", "203.0.114.5"),
];

#[test]
fn a_network_parses_and_contains() {
    let ip = |text: &str| text.parse::<IpAddr>().unwrap();
    for (entry, inside, outside) in NETWORKS {
        let network = Network::parse(entry).unwrap();
        assert!(network.contains(ip(inside)), "{entry} holds {inside}");
        assert!(
            !network.contains(ip(outside)),
            "{entry} leaves {outside} out"
        );
    }
    for (bad, why) in [
        ("", "is not an IP address or range"),
        ("office", "is not an IP address or range"),
        ("203.0.113", "is not an IP address or range"),
        ("203.0.113.0/", "0 to 32"),
        ("203.0.113.0/33", "0 to 32"),
        ("203.0.113.0/-1", "0 to 32"),
        ("203.0.113.0/24/8", "0 to 32"),
        ("::ffff:203.0.113.0/120", "0 to 32"),
        ("2001:db8::/129", "0 to 128"),
    ] {
        let said = Network::parse(bad).unwrap_err();
        assert!(said.contains(why) && said.contains(bad), "{bad}: {said}");
    }
}

/// Closest existing test: `a_network_parses_and_contains` above. It asks for single addresses, and its table has no place for a second
/// network (issue #1888).
#[test]
fn a_network_lies_inside_itself_and_every_wider_one() {
    for (inner, outer) in [
        ("203.0.113.9/32", "203.0.113.0/24"),
        ("203.0.113.128/25", "203.0.113.0/24"),
        ("203.0.113.0/24", "0.0.0.0/0"),
        ("::ffff:203.0.113.9", "203.0.113.0/24"),
        ("2001:db8:7::/48", "2001:db8::/32"),
        ("2001:db8::7", "::/0"),
    ] {
        let [small, large] = [inner, outer].map(|text| Network::parse(text).unwrap());
        assert!(small.is_inside(&large), "{inner} in {outer}");
        assert!(!large.is_inside(&small), "{outer} in {inner}");
        assert!(small.is_inside(&small) && large.is_inside(&large));
    }
    for (one, other) in [
        ("203.0.113.0/25", "203.0.113.128/25"),
        ("203.0.114.9/32", "203.0.113.0/24"),
        ("203.0.113.9/32", "::/0"),
        ("2001:db8::7", "0.0.0.0/0"),
    ] {
        let [one, other] = [one, other].map(|text| Network::parse(text).unwrap());
        assert!(!one.is_inside(&other), "{one} in {other}");
        assert!(!other.is_inside(&one), "{other} in {one}");
    }
}

/// Closest existing test: `a_network_parses_and_contains` above. It asks which addresses a network holds, and its table has no place
/// for how an entry is written back.
#[test]
fn a_network_is_written_in_one_normal_form() {
    for (entry, normal) in [
        ("203.0.113.7", "203.0.113.7/32"),
        (" 203.0.113.77 / 24 ", "203.0.113.0/24"),
        ("::ffff:203.0.113.77/24", "203.0.113.0/24"),
        ("203.0.113.7/0", "0.0.0.0/0"),
        ("2001:DB8::7", "2001:db8::7/128"),
        ("2001:db8:0:1:ffff::1/64", "2001:db8:0:1::/64"),
        ("2001:db8::7/0", "::/0"),
    ] {
        for text in [entry, normal] {
            let network = Network::parse(text).unwrap();
            assert_eq!(network.to_string(), normal, "{text}");
        }
    }
}
