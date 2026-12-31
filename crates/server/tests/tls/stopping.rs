//! An ordered stop of the server over TLS (issue #1529): the port closes, and the clients that had connected before are still served
//! (issue #1721), however far their handshake had come.

use super::client;
use super::common::capture::capture;
use super::tls_pair::pair;
use headla::tls::{Tls, TlsListener};
use headla_api::Edge;
use headla_testkit::{with_env, Env};
use rustls::pki_types::ServerName;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{copy_bidirectional, duplex, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;

/// A TLS listener on a free port, its address, and what connects to it.
async fn listening(name: &str) -> (TlsListener, SocketAddr, TlsConnector) {
    let (cert, key, pem) = pair(name);
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = tcp.local_addr().unwrap();
    let listener = TlsListener::start(tcp, Tls::load(&cert, &key).unwrap(), None).unwrap();
    (listener, addr, client(&pem, &[&rustls::version::TLS13]))
}

/// The name in the certificate.
fn localhost() -> ServerName<'static> {
    ServerName::try_from("localhost").unwrap()
}

/// The app of `env` on `listener`, asked to stop before it takes its first client; the clients have `limit` to finish.
fn stopped(env: &Env, listener: TlsListener, limit: Duration) -> impl Future<Output = ()> + use<> {
    let services = Arc::new(env.offline_services());
    let edge = Edge::standard(&services).with_tls(true);
    let stop = (std::future::ready(()), limit);
    headla::connections::serve_until(listener, services, edge, stop)
}

/// Issue #1529. Closest test: `a_client_that_stops_in_its_headers_is_closed_over_tls_too`, whose server is never asked to stop.
#[tokio::test]
async fn a_stop_closes_the_port_and_answers_the_open_request_over_tls_too() {
    with_env(true, |env| async move {
        let (listener, addr, connector) = listening("stop").await;
        let services = Arc::new(env.offline_services());
        let edge = Edge::standard(&services).with_tls(true);
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let asked = async move {
            let _ = stopped.await;
        };
        let limit = (asked, Duration::from_secs(60));
        let serving = headla::connections::serve_until(listener, services, edge, limit);
        let serving = tokio::spawn(serving);
        let connected = TcpStream::connect(addr).await.unwrap();
        let mut stream = connector.connect(localhost(), connected).await.unwrap();
        let head = "POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 2\r\nExpect: 100-continue\r\n\r\n";
        stream.write_all(head.as_bytes()).await.unwrap();
        stream.read_exact(&mut [0; 25]).await.unwrap();
        stop.send(()).unwrap();
        let since = Instant::now();
        // The port is free again without one more client, which a connection tried here would be.
        while tokio::net::TcpListener::bind(addr).await.is_err() {
            assert!(since.elapsed() < Duration::from_secs(15), "the port is open");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        stream.write_all(b"{}").await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 4"), "{answer}");
        assert!(answer.contains("application/problem+json"), "{answer}");
        serving.await.unwrap();
    })
    .await;
}

/// Ask for the health of the server on a connection that is ready for it.
async fn ask(stream: &mut (impl AsyncWrite + Unpin)) {
    let request = b"GET /server/ping HTTP/1.1\r\nHost: localhost\r\n\r\n";
    stream.write_all(request).await.unwrap();
}

/// The server answers and closes the connection.
async fn assert_answered(mut stream: impl AsyncRead + Unpin, who: &str) {
    let mut answer = String::new();
    let read = timeout(Duration::from_secs(20), stream.read_to_string(&mut answer)).await;
    read.expect("the connection is still open").unwrap();
    assert!(answer.starts_with("HTTP/1.1 200"), "{who}: {answer:?}");
}

/// Issue #1721. Closest test: `a_stop_closes_the_port_and_answers_the_open_request_over_tls_too`, whose connection the server had taken;
/// here the server is asked to stop before it takes its first one.
#[tokio::test]
async fn a_stop_serves_the_clients_that_had_connected_wherever_their_handshake_is() {
    with_env(true, |env| async move {
        let (listener, addr, connector) = listening("late").await;
        // The listener takes the connections in order, so this one is taken, and its handshake under way, when the next one is ready.
        let under_way = TcpStream::connect(addr).await.unwrap();
        let ready = TcpStream::connect(addr).await.unwrap();
        let mut ready = connector.connect(localhost(), ready).await.unwrap();
        ask(&mut ready).await;
        // Connected without giving the listener a chance to take it: it waits in the system.
        let waiting = std::net::TcpStream::connect(addr).unwrap();
        waiting.set_nonblocking(true).unwrap();
        let serving = stopped(&env, listener, Duration::from_secs(120));
        let serving = tokio::spawn(serving);
        assert_answered(ready, "ready").await;
        let waiting = TcpStream::from_std(waiting).unwrap();
        for (who, tcp) in [("under way", under_way), ("waiting", waiting)] {
            let shaken = connector.connect(localhost(), tcp).await;
            let mut stream = shaken.unwrap_or_else(|e| panic!("{who}: {e}"));
            ask(&mut stream).await;
            assert_answered(stream, who).await;
        }
        let ended = timeout(Duration::from_secs(20), serving).await;
        ended.expect("the stop waits for ever").unwrap();
    })
    .await;
}

/// Issue #1721. Closest test: the one above, whose clients all go on with their handshake; here one of them never sends a byte.
#[tokio::test]
async fn a_stop_waits_for_a_handshake_that_has_begun_but_not_for_a_silent_client() {
    with_env(true, |env| async move {
        let (listener, addr, connector) = listening("silent").await;
        let mut silent = TcpStream::connect(addr).await.unwrap();
        // This one sends the first byte of its handshake before the stop, and the rest when the silent one has been given up.
        let mut begun = TcpStream::connect(addr).await.unwrap();
        let (near, mut far) = duplex(64 * 1024);
        let shaking = tokio::spawn(connector.connect(localhost(), near).into_fallible());
        begun.write_u8(far.read_u8().await.unwrap()).await.unwrap();
        let serving = stopped(&env, listener, Duration::from_secs(120));
        let serving = tokio::spawn(serving);
        let given_up = timeout(Duration::from_secs(20), silent.read(&mut [0; 1])).await;
        assert_eq!(given_up.expect("the silent client is held").unwrap(), 0);
        tokio::spawn(async move { copy_bidirectional(&mut far, &mut begun).await });
        let shaken = shaking.await.unwrap();
        let mut stream = shaken.unwrap_or_else(|(e, _)| panic!("the begun handshake was cut: {e}"));
        ask(&mut stream).await;
        assert_answered(stream, "begun").await;
        let ended = timeout(Duration::from_secs(20), serving).await;
        ended.expect("the stop waits for ever").unwrap();
    })
    .await;
}

/// Issue #1721. Closest test: `a_request_that_never_ends_is_cut_when_the_time_of_the_stop_is_over` of
/// `crates/server/tests/slow_clients/stopping.rs`, whose client has an open request; here it is still in its handshake.
#[tokio::test]
async fn the_log_says_when_a_client_was_cut_that_was_still_connecting() {
    with_env(true, |env| async move {
        let (log, _guard) = capture().await;
        let (listener, addr, connector) = listening("cut").await;
        let mut begun = TcpStream::connect(addr).await.unwrap();
        begun.write_u8(22).await.unwrap();
        // This one is served after the stop, so it is not open any more when the time is over.
        let ready = TcpStream::connect(addr).await.unwrap();
        let mut ready = connector.connect(localhost(), ready).await.unwrap();
        ask(&mut ready).await;
        // Shorter than a handshake may take.
        let serving = stopped(&env, listener, Duration::from_secs(5));
        let (ended, ()) = tokio::join!(
            timeout(Duration::from_secs(20), serving),
            assert_answered(ready, "ready")
        );
        ended.expect("the stop waits for ever");
        let text = log.text();
        let cut = text.lines().find(|line| line.contains("were cut"));
        let cut = cut.unwrap_or_else(|| panic!("nothing was cut: {text}"));
        assert!(cut.contains("open=0 still_connecting=true"), "{cut}");
    })
    .await;
}
