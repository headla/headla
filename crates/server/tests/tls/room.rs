//! The places of the connections over TLS (issue #1959; OWASP ASVS 5.0.0 V15.2.2): a client has one from the moment it is taken, so
//! those that never finish their handshake cannot use up the open files of the server.
//!
//! Closest test: `a_connection_beyond_the_limit_waits_until_another_ends` of `crates/server/tests/held_by_visitors.rs`. It cannot be
//! extended: it speaks plain HTTP, where a connection has no handshake that could go uncounted.

use super::client;
use super::tls_pair::pair;
use headla::tls::{Tls, TlsListener};
use headla_api::Edge;
use headla_testkit::with_env;
use rustls::pki_types::ServerName;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::client::TlsStream;
use tokio_rustls::TlsConnector;

/// Longest the test waits for the server.
const PATIENCE: Duration = Duration::from_secs(20);

/// Connect, finish the handshake and get an answer; the connection stays open.
async fn answered(addr: SocketAddr, connector: TlsConnector) -> TlsStream<TcpStream> {
    let tcp = TcpStream::connect(addr).await.unwrap();
    let name = ServerName::try_from("localhost").unwrap();
    let mut stream = connector.connect(name, tcp).await.unwrap();
    let request = b"GET /server/ping HTTP/1.1\r\nHost: localhost\r\n\r\n";
    stream.write_all(request).await.unwrap();
    let mut status = [0; 12];
    stream.read_exact(&mut status).await.unwrap();
    assert_eq!(&status, b"HTTP/1.1 200");
    stream
}

#[tokio::test]
async fn a_client_counts_as_a_connection_from_before_its_handshake_until_it_ends() {
    with_env(true, |env| async move {
        let (cert, key, pem) = pair("room");
        let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = tcp.local_addr().unwrap();
        let services = Arc::new(env.offline_services());
        let mut edge = Edge::standard(&services).with_tls(true);
        edge.holds.connections = Some(2);
        let tls = Tls::load(&cert, &key).unwrap();
        let listener = TlsListener::start(tcp, tls, edge.holds.connections).unwrap();
        tokio::spawn(headla::connections::serve(listener, services, edge));
        let connector = client(&pem, &[&rustls::version::TLS13]);
        // The clients are taken in the order in which they came, so this one is in its handshake once the next one has its answer.
        let silent = TcpStream::connect(addr).await.unwrap();
        let served = timeout(PATIENCE, answered(addr, connector.clone())).await;
        let served = served.expect("there is room for two");
        // First a client in its handshake makes room, then one that was served.
        let mut third = tokio::spawn(answered(addr, connector.clone()));
        let early = timeout(Duration::from_secs(1), &mut third).await;
        assert!(early.is_err(), "a client in its handshake took no place");
        drop(silent);
        let third = timeout(PATIENCE, third).await;
        let _third = third.expect("its place was not given back").unwrap();
        let mut fourth = tokio::spawn(answered(addr, connector));
        let early = timeout(Duration::from_secs(1), &mut fourth).await;
        assert!(early.is_err(), "a client that is served took no place");
        drop(served);
        let fourth = timeout(PATIENCE, fourth).await;
        fourth.expect("its place was not given back").unwrap();
    })
    .await;
}
