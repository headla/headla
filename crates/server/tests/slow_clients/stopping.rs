//! An ordered stop of the server (issue #1529): it does not wait for a connection without a request, and only for a time for one whose
//! request never ends. A client that had connected before the stop is still served (issue #1721).

use super::common::capture::capture;
use super::common::Services;
use super::{post, until_closed, LONG, PATIENCE};
use headla_api::Edge;
use headla_testkit::with_env;
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::timeout;

/// Serve `services` until the sender is used or dropped; open requests have `limit` to finish then.
async fn serve(
    services: &Services,
    limit: Duration,
) -> (SocketAddr, oneshot::Sender<()>, JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let edge = Edge::standard(services);
    let (stop, stopped) = oneshot::channel();
    let asked = async move {
        let _ = stopped.await;
    };
    let serving =
        headla::connections::serve_until(listener, services.clone(), edge, (asked, limit));
    (addr, stop, tokio::spawn(serving))
}

/// The start of what the server sends, `sent` having been written on a new connection.
async fn begun(addr: SocketAddr, sent: &str) -> (TcpStream, String) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(sent.as_bytes()).await.unwrap();
    let mut start = [0; 12];
    let read = timeout(PATIENCE, stream.read_exact(&mut start)).await;
    read.expect("no answer came").unwrap();
    (stream, String::from_utf8_lossy(&start).into_owned())
}

/// Issue #1529. Closest test: `a_kept_connection_that_waits_between_two_requests_still_works`, whose server is never asked to stop.
#[tokio::test]
async fn a_stop_does_not_wait_for_a_connection_without_a_request() {
    with_env(true, |env| async move {
        let services = Services::new(env.offline_services());
        let (addr, stop, serving) = serve(&services, LONG).await;
        let mut silent = TcpStream::connect(addr).await.unwrap();
        // Its answer shows that the server has taken the silent connection too, which came before it.
        let ping = "GET /server/ping HTTP/1.1\r\nHost: x\r\n\r\n";
        let (mut kept, start) = begun(addr, ping).await;
        assert_eq!(start, "HTTP/1.1 200");
        stop.send(()).unwrap();
        let ended = timeout(PATIENCE, serving).await;
        ended
            .expect("the stop waits for an unused connection")
            .unwrap();
        assert_eq!(until_closed(&mut silent).await, "");
        until_closed(&mut kept).await;
    })
    .await;
}

/// Issue #1529. Closest test: `a_body_that_stops_half_way_is_refused_wherever_it_is_read`, where the limit on the body ends the wait; here
/// it is far longer than the time of the stop.
#[tokio::test]
async fn a_request_that_never_ends_is_cut_when_the_time_of_the_stop_is_over() {
    with_env(true, |env| async move {
        let (log, _guard) = capture().await;
        let services = Services::new(env.offline_services());
        let limit = Duration::from_secs(1);
        let (addr, stop, serving) = serve(&services, limit).await;
        let kind = "application/json";
        let head = post("/auth/login", kind, 5_000, "Expect: 100-continue\r\n");
        let (mut open, start) = begun(addr, &head).await;
        assert_eq!(start, "HTTP/1.1 100");
        let since = Instant::now();
        stop.send(()).unwrap();
        let ended = timeout(PATIENCE, serving).await;
        ended.expect("the stop waits for ever").unwrap();
        assert!(since.elapsed() >= limit, "cut after {:?}", since.elapsed());
        // The rest of the line that asked for the body, and no answer.
        assert_eq!(until_closed(&mut open).await, " Continue\r\n\r\n");
        let text = log.text();
        assert!(text.contains("open=1 still_connecting=false"), "{text}");
    })
    .await;
}

/// Issue #1721. Closest test: `a_stop_does_not_wait_for_a_connection_without_a_request`, whose server took every connection before it was
/// asked to stop; here none of them was taken yet, and they wait in the system.
#[tokio::test]
async fn a_stop_serves_the_clients_that_had_connected_and_were_not_taken_yet() {
    with_env(true, |env| async move {
        let services = Services::new(env.offline_services());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let ping = b"GET /server/ping HTTP/1.1\r\nHost: x\r\n\r\n";
        let mut clients = Vec::new();
        for _ in 0..5 {
            let mut client = TcpStream::connect(addr).await.unwrap();
            client.write_all(ping).await.unwrap();
            clients.push(client);
        }
        // Its request is still on the way when the server stops.
        let mut late = TcpStream::connect(addr).await.unwrap();
        let edge = Edge::standard(&services);
        let stop = (std::future::ready(()), LONG);
        let serving = headla::connections::serve_until(listener, services.clone(), edge, stop);
        let serving = tokio::spawn(serving);
        let assert_served = |answer: String| {
            assert!(answer.starts_with("HTTP/1.1 200"), "{answer:?}");
            let lower = answer.to_ascii_lowercase();
            assert!(lower.contains("connection: close"), "{answer}");
        };
        for client in &mut clients {
            assert_served(until_closed(client).await);
        }
        let refused = TcpStream::connect(addr).await;
        assert!(refused.is_err(), "the port is still open");
        late.write_all(ping).await.unwrap();
        assert_served(until_closed(&mut late).await);
        let ended = timeout(PATIENCE, serving).await;
        ended.expect("the stop waits for ever").unwrap();
    })
    .await;
}
