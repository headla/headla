//! Tests of the trusted proxies: ranges, the client address, and when HTTPS is believed.

use super::*;

fn ip(s: &str) -> IpAddr {
    s.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))
}

fn proxies(list: &str) -> TrustedProxies {
    TrustedProxies::parse(list).unwrap_or_default()
}

/// What `t` says about a request from `peer` with these lines of `Forwarded`, `X-Forwarded-For` and `X-Forwarded-Proto`.
fn reported(t: &TrustedProxies, peer: IpAddr, lines: [&[&'static str]; 3]) -> Reported {
    t.reported(peer, |name| {
        match name {
            "forwarded" => lines[0],
            "x-forwarded-for" => lines[1],
            "x-forwarded-proto" => lines[2],
            other => panic!("{other} is read"),
        }
        .iter()
        .map(|line| Cow::from(*line))
        .collect()
    })
}

fn client(
    t: &TrustedProxies,
    peer: IpAddr,
    forwarded: &[&'static str],
    x: &[&'static str],
) -> IpAddr {
    reported(t, peer, [forwarded, x, &[]]).client
}

fn https(t: &TrustedProxies, peer: IpAddr, forwarded: &[&'static str], x: &[&'static str]) -> bool {
    reported(t, peer, [forwarded, &[], x]).https
}

#[test]
fn addresses_and_ranges_are_read_and_a_bad_entry_is_named() {
    let t = proxies("10.0.0.0/8, 192.168.1.5 fd00::/8,::1");
    assert!(t.trusts(ip("10.200.3.4")) && t.trusts(ip("192.168.1.5")));
    assert!(!t.trusts(ip("192.168.1.6")) && !t.trusts(ip("11.0.0.1")));
    assert!(t.trusts(ip("fd12::1")) && t.trusts(ip("::1")) && !t.trusts(ip("fe80::1")));
    assert!(t.trusts(ip("::ffff:10.1.1.1")), "IPv4 inside IPv6");
    for bad in ["10.0.0.0/33", "nope", "10.0.0.0/x", "::1/129"] {
        let why = TrustedProxies::parse(&format!("10.0.0.1,{bad}")).unwrap_err();
        assert!(why.contains(bad), "{why}");
    }
    assert!(proxies("").is_empty() && TrustedProxies::none().is_empty());
    assert!(
        proxies("0.0.0.0/0").trusts(ip("8.8.8.8")),
        "a /0 trusts everyone"
    );
}

#[test]
fn headers_from_a_peer_that_is_not_trusted_are_ignored() {
    let t = proxies("10.0.0.0/8");
    let spoofed = ["1.2.3.4"];
    assert_eq!(
        client(&t, ip("203.0.113.9"), &[], &spoofed),
        ip("203.0.113.9")
    );
    let forwarded = ["for=1.2.3.4"];
    assert_eq!(
        client(&t, ip("203.0.113.9"), &forwarded, &[]),
        ip("203.0.113.9")
    );
    assert_eq!(
        client(&TrustedProxies::none(), ip("10.0.0.1"), &[], &spoofed),
        ip("10.0.0.1")
    );
}

#[test]
fn a_trusted_proxy_gives_the_rightmost_address_that_is_not_a_proxy() {
    let t = proxies("10.0.0.0/8");
    let peer = ip("10.0.0.1");
    assert_eq!(client(&t, peer, &[], &["198.51.100.7"]), ip("198.51.100.7"));
    // The client wrote the first entry to look like someone else; only the right one counts.
    let chain = ["6.6.6.6, 198.51.100.7, 10.0.0.2"];
    assert_eq!(client(&t, peer, &[], &chain), ip("198.51.100.7"));
    // Several header lines are one list.
    assert_eq!(
        client(&t, peer, &[], &["6.6.6.6", "198.51.100.7"]),
        ip("198.51.100.7")
    );
    // Every hop a proxy: the leftmost is the client. No header: the peer.
    assert_eq!(
        client(&t, peer, &[], &["10.9.9.9, 10.8.8.8"]),
        ip("10.9.9.9")
    );
    assert_eq!(client(&t, peer, &[], &[]), peer);
}

#[test]
fn the_forwarded_header_of_rfc_7239_is_read_with_ports_quotes_and_ipv6() {
    let t = proxies("10.0.0.0/8, fd00::/8").reading(ProxyHeader::Forwarded);
    let peer = ip("10.0.0.1");
    let lines = ["for=192.0.2.60;proto=http;by=203.0.113.43"];
    assert_eq!(client(&t, peer, &lines, &[]), ip("192.0.2.60"));
    let lines = ["For=\"[2001:db8:cafe::17]:4711\", for=10.1.1.1"];
    assert_eq!(client(&t, peer, &lines, &[]), ip("2001:db8:cafe::17"));
    let lines = ["for=\"192.0.2.43:47011\""];
    assert_eq!(client(&t, peer, &lines, &[]), ip("192.0.2.43"));
    // X-Forwarded-For is not read beside it, nor in its place.
    assert_eq!(client(&t, peer, &[], &["198.51.100.7"]), peer);
    assert_eq!(
        client(&t, peer, &["for=192.0.2.60"], &["198.51.100.7"]),
        ip("192.0.2.60")
    );
    // `unknown` and obfuscated nodes are no address: the search stops at the proxy before.
    assert_eq!(client(&t, peer, &["for=unknown"], &[]), peer);
    assert_eq!(
        client(&t, peer, &["for=192.0.2.60, for=_hidden"], &[]),
        peer
    );
    assert_eq!(client(&t, peer, &["by=10.0.0.9"], &[]), peer);
}

#[test]
fn x_forwarded_for_entries_with_ports_or_garbage_do_not_break_it() {
    let t = proxies("10.0.0.0/8");
    let peer = ip("10.0.0.1");
    assert_eq!(
        client(&t, peer, &[], &["198.51.100.7:5555"]),
        ip("198.51.100.7")
    );
    assert_eq!(client(&t, peer, &[], &["2001:db8::1"]), ip("2001:db8::1"));
    assert_eq!(
        client(&t, peer, &[], &["[2001:db8::2]:80"]),
        ip("2001:db8::2")
    );
    // Garbage on the right stops the search at the proxy; garbage on the left is never reached.
    assert_eq!(client(&t, peer, &[], &["198.51.100.7, <script>"]), peer);
    assert_eq!(
        client(&t, peer, &[], &["<script>, 198.51.100.7"]),
        ip("198.51.100.7")
    );
}

#[test]
fn https_is_believed_only_from_a_trusted_proxy_and_by_its_last_word() {
    let t = proxies("10.0.0.0/8");
    let (proxy, other) = (ip("10.0.0.7"), ip("203.0.113.9"));
    assert!(https(&t, proxy, &[], &["https"]));
    let rfc = t.clone().reading(ProxyHeader::Forwarded);
    assert!(https(&rfc, proxy, &["for=1.2.3.4;proto=https"], &[]));
    assert!(https(
        &rfc,
        proxy,
        &["for=9.9.9.9;proto=http, for=1.2.3.4;proto=\"HTTPS\""],
        &[]
    ));
    assert!(https(&t, proxy, &[], &["http, https"]));
    assert!(
        !https(&t, proxy, &[], &["https, http"]),
        "the last proxy decides"
    );
    assert!(!https(&t, proxy, &[], &["http"]) && !https(&t, proxy, &[], &[]));
    for t in [&t, &rfc] {
        assert!(
            !https(t, other, &["proto=https"], &["https"]),
            "an outsider cannot claim it"
        );
    }
    assert!(!https(&TrustedProxies::none(), proxy, &[], &["https"]));
}

/// Issue #1858. The closest test, `the_forwarded_header_of_rfc_7239_is_read_with_ports_quotes_and_ipv6`, is about the parts of one header.
#[test]
fn only_the_header_that_the_operator_names_is_read_and_the_other_one_is_told() {
    let x = proxies("10.0.0.0/8");
    let rfc = x.clone().reading(ProxyHeader::Forwarded);
    let (proxy, seven) = (ip("10.0.0.1"), ip("198.51.100.7"));
    let both: [&[&'static str]; 3] = [&["for=1.2.3.4;proto=http"], &["198.51.100.7"], &["https"]];
    let said = |client, https, ignored| Reported {
        client,
        https,
        ignored,
    };
    assert_eq!(
        reported(&x, proxy, both),
        said(seven, true, Some("forwarded"))
    );
    assert_eq!(
        reported(&rfc, proxy, both),
        said(ip("1.2.3.4"), false, Some("x-forwarded-for"))
    );
    // The scheme is no way round it either: the header that is not read never fills a gap.
    assert_eq!(
        reported(&x, proxy, [&["for=1.2.3.4;proto=https"], &[], &[]]),
        said(proxy, false, Some("forwarded"))
    );
    assert_eq!(
        reported(&rfc, proxy, [&["for=1.2.3.4"], &[], &["https"]]),
        said(ip("1.2.3.4"), false, Some("x-forwarded-proto"))
    );
    // Nothing to tell: no other header, or a peer that is no proxy.
    let own = reported(&x, proxy, [&[], &["198.51.100.7"], &["https"]]);
    assert_eq!(own, said(seven, true, None));
    let own = reported(&rfc, proxy, [&["for=1.2.3.4"], &[], &[]]);
    assert_eq!(own, said(ip("1.2.3.4"), false, None));
    assert_eq!(reported(&x, seven, both), said(seven, false, None));
}

#[test]
fn the_name_of_the_header_is_read_in_any_case_and_another_one_is_refused() {
    for (text, header) in [
        ("", ProxyHeader::XForwardedFor),
        (" X-Forwarded-For ", ProxyHeader::XForwardedFor),
        ("forwarded", ProxyHeader::Forwarded),
    ] {
        assert_eq!(ProxyHeader::parse(text), Ok(header), "{text:?}");
    }
    for wrong in ["x-real-ip", "forwarded,x-forwarded-for"] {
        let why = ProxyHeader::parse(wrong).unwrap_err();
        assert!(why.contains(wrong), "{why}");
    }
}

#[test]
fn a_server_without_tls_or_a_trusted_proxy_is_warned_about_a_proxy_in_front() {
    // Issue #627: behind a proxy nobody listed, every client counts as the proxy's address.
    let warning = proxies("").start_warning(false).unwrap_or_default();
    assert!(warning.contains("HEADLA_TRUSTED_PROXIES"), "{warning}");
    assert_eq!(
        proxies("").start_warning(true),
        None,
        "Headla ends TLS itself"
    );
    assert_eq!(proxies("10.0.0.0/8").start_warning(false), None);
}
