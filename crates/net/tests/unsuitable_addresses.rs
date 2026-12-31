//! The outbound client never calls a link-local, unspecified or multicast address (OWASP ASVS 5.0.0 V1.3.6). Closest existing test:
//! `a_receiver_that_fails_or_cannot_be_reached_is_a_failed_delivery_with_a_reason_and_no_body` of the services, which cannot say where a
//! host name leads. `0.0.0.0` reaches the receiver on this machine, so a call that is not refused is heard.

use headla_core::net::hosts::OutboundHosts;
use headla_net::{Client, SendError};
use headla_testkit::receiver::Receiver;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;

/// The longest a call may take: one that goes to a link-local address waits for minutes.
const LIMIT: Duration = Duration::from_secs(20);

/// A client for which every host name leads to `ips`.
fn leading_to(ips: &'static [&'static str]) -> Client {
    Client::with_lookup(
        OutboundHosts::Every,
        Arc::new(|_| {
            Ok(ips
                .iter()
                .filter_map(|i| i.parse::<IpAddr>().ok())
                .collect())
        }),
    )
}

/// The address of the receiver with another host in it.
fn at(receiver: &Receiver, host: &str) -> String {
    receiver.url.replace("127.0.0.1", host)
}

/// Why the call failed.
async fn refusal(client: &Client, url: &str) -> String {
    let call = tokio::time::timeout(LIMIT, client.get(url, &[], 1024));
    match call.await.expect("in time") {
        Err(SendError::Unreachable(why)) => why,
        other => panic!("{url} was not refused: {other:?}"),
    }
}

#[tokio::test]
async fn a_name_that_leads_to_an_unsuitable_address_is_refused_and_nothing_is_sent() {
    let receiver = Receiver::start(&[], 204).await;
    let client = leading_to(&["0.0.0.0", "169.254.169.254"]);
    let why = refusal(&client, &at(&receiver, "hooks.example.com")).await;
    assert!(why.contains("does not call"), "{why}");
    assert!(receiver.seen().is_empty());
}

#[tokio::test]
async fn an_ip_in_the_address_is_judged_by_the_same_rule() {
    let receiver = Receiver::start(&[], 204).await;
    for bad in [
        "0.0.0.0",
        "[::ffff:0.0.0.0]",
        "169.254.169.254",
        "[fe80::1]",
    ] {
        let why = refusal(&Client::new(OutboundHosts::Every), &at(&receiver, bad)).await;
        assert!(why.contains("does not call"), "{bad}: {why}");
    }
    assert!(receiver.seen().is_empty());
}

#[tokio::test]
async fn a_name_with_a_good_address_too_is_called_there_and_so_is_a_name_of_this_machine() {
    let receiver = Receiver::start(&[], 204).await;
    let mixed = leading_to(&["169.254.169.254", "127.0.0.1"]);
    for (client, host) in [
        (mixed, "hooks.example.com"),
        (Client::new(OutboundHosts::Every), "localhost"),
        (Client::new(OutboundHosts::Every), "127.0.0.1"),
    ] {
        let url = at(&receiver, host);
        let answer = tokio::time::timeout(LIMIT, client.get(&url, &[], 1024)).await;
        let answer = answer.expect("in time").expect("an answer");
        assert_eq!(answer.status, 204, "{host}");
    }
    assert_eq!(receiver.seen().len(), 3);
}

#[tokio::test]
async fn a_name_that_leads_nowhere_is_not_blamed_on_the_rule() {
    let why = refusal(&leading_to(&[]), "http://hooks.example.com/").await;
    assert!(!why.contains("does not call"), "{why}");
}

/// The look-up of a test stands in front of the encrypted connections too: the first bytes that arrive are a TLS handshake.
#[tokio::test]
async fn an_encrypted_call_goes_to_the_address_the_name_leads_to() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let port = listener.local_addr().expect("an address").port();
    let first = async {
        let (mut stream, _) = listener.accept().await.expect("a connection");
        stream.read_u8().await.expect("a byte")
    };
    let client = leading_to(&["127.0.0.1"]);
    let url = format!("https://hooks.example.com:{port}/");
    let call = async { client.get(&url, &[], 1024).await };
    let both = tokio::time::timeout(LIMIT, async { tokio::join!(first, call) });
    let (byte, answer) = both.await.expect("in time");
    // 22 is the content type "handshake" (RFC 8446 section 5.1); the receiver then hangs up.
    assert_eq!(byte, 22);
    assert!(matches!(answer, Err(SendError::Unreachable(_))));
}
