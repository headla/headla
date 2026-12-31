//! Which addresses are never called. Closest existing test: the list of refused addresses in `automations/automations_tests.rs`, which goes
//! through the check of a webhook, whose answer does not tell the refused IPs from the other faults of an address it accepts or refuses.

use super::*;

fn unsuitable(ip: &str) -> bool {
    is_unsuitable_ip(ip.parse().expect("an IP"))
}

#[test]
fn a_link_local_an_unspecified_and_a_multicast_address_are_never_called() {
    for bad in [
        "0.0.0.0",
        "169.254.0.1",
        "169.254.169.254",
        "224.0.0.1",
        "239.255.255.255",
        "::",
        "fe80::1",
        "febf::1",
        "ff02::1",
        "::ffff:169.254.169.254",
        "::ffff:0.0.0.0",
        // An IPv4 address inside an IPv6 one: NAT64 (RFC 6052 section 2.1), 6to4 (RFC 3056 section 2), IPv4-compatible (RFC 4291 section 2.5.5.1).
        "64:ff9b::a9fe:a9fe",
        "64:ff9b::",
        "64:ff9b::e000:1",
        "2002:a9fe:a9fe::",
        "2002:a9fe:a9fe:1:2:3:4:5",
        "2002::1",
        "::169.254.169.254",
        "::224.0.0.1",
        // Where cloud machines get their keys outside the link-local network.
        "fd00:ec2::254",
        "100.100.100.200",
        "::ffff:100.100.100.200",
        "64:ff9b::6464:64c8",
    ] {
        assert!(unsuitable(bad), "{bad}");
    }
}

#[test]
fn this_machine_a_private_network_and_the_internet_may_be_called() {
    for good in [
        "127.0.0.1",
        "::1",
        "::ffff:127.0.0.1",
        "10.0.0.5",
        "172.16.0.1",
        "192.168.1.20",
        "169.253.255.255",
        "169.255.0.1",
        "223.255.255.255",
        "fd00::1",
        "fec0::1",
        "2606:4700::1111",
        "93.184.215.14",
        // The same forms around an IPv4 address that may be called, and addresses beside their prefixes.
        "64:ff9b::7f00:1",
        "64:ff9b::a00:5",
        "2002:a00:5::1",
        "::10.0.0.5",
        "64:ff9b:0:0:0:1:a9fe:a9fe",
        "65:ff9b::a9fe:a9fe",
        "2003:a9fe:a9fe::",
        "0:0:0:0:0:1:a9fe:a9fe",
        "fd00:ec2::253",
        "fd00:ec2::1:254",
        "100.100.100.199",
        "100.100.100.201",
    ] {
        assert!(!unsuitable(good), "{good}");
    }
}

/// Closest test: `a_link_local_an_unspecified_and_a_multicast_address_are_never_called`, which judges one address and not the list that a
/// host name leads to.
#[test]
fn of_the_addresses_of_a_host_the_suitable_ones_stay_and_a_host_without_one_is_refused() {
    let ips = |list: &[&str]| -> Vec<IpAddr> {
        list.iter().map(|ip| ip.parse().expect("an IP")).collect()
    };
    let mixed = ips(&["169.254.169.254", "10.0.0.5", "fe80::1", "::1", "0.0.0.0"]);
    assert_eq!(suitable(mixed), Ok(ips(&["10.0.0.5", "::1"])));
    assert_eq!(
        suitable(ips(&["100.100.100.200", "ff02::1"])),
        Err(Unsuitable)
    );
    // A name that leads nowhere breaks no rule.
    assert_eq!(suitable(Vec::new()), Ok(Vec::new()));
    assert!(Unsuitable.to_string().contains("does not call"));
}
