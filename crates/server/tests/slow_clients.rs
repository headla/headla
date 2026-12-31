//! A client that sends its request too slowly (issue #1487; OWASP ASVS 5.0.0 V15.2.2; RFC 9110 section 15.5.9): the headers have to
//! arrive within a limit, a body may not stand still for longer than another, and a client that keeps moving, or keeps its
//! connection for the next request (`kept`), is served. The same holds for a client that reads its answer too slowly (issue #1562, `answers`,
//! `few_files`). None of them holds an ordered stop of the server for longer than its limit (issue #1529, `stopping`). The tests
//! talk to the served app with raw bytes and use short limits.
//!
//! Closest tests: those of `http_framing.rs`, whose requests arrive in one piece on a server with the real limits of 30 seconds.
//! They cannot be extended: every test here needs a server with limits of its own and controls when each piece is sent.

#[path = "slow_clients/answers.rs"]
mod answers;
mod common;
#[path = "slow_clients/few_files.rs"]
mod few_files;
#[path = "slow_clients/kept.rs"]
mod kept;
#[path = "slow_clients/stopping.rs"]
mod stopping;

use common::api::as_admin;
use common::capture::capture;
use common::Services;
use headla_api::http::edge::ReadLimits;
use headla_api::Edge;
use headla_testkit::with_env;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

/// A limit that no test here is meant to meet.
const LONG: Duration = Duration::from_secs(120);
/// Longest a test waits for the server.
const PATIENCE: Duration = Duration::from_secs(20);

/// Serve `services` on a free port with these limits; the address.
async fn serve(services: &Services, headers: Duration, body_pause: Duration) -> SocketAddr {
    let limits = ReadLimits {
        headers,
        body_pause,
        answer_pause: LONG,
        ..ReadLimits::default()
    };
    serve_within(services, limits).await
}

/// The same with every limit given.
async fn serve_within(services: &Services, limits: ReadLimits) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let mut edge = Edge::standard(services);
    edge.read_limits = limits;
    tokio::spawn(headla::connections::serve(listener, services.clone(), edge));
    addr
}

/// What the server sends until it closes the connection. Not checked against the OpenAPI document on purpose: these tests read
/// refusals and the status of an answer.
async fn until_closed(stream: &mut TcpStream) -> String {
    let mut got = Vec::new();
    let read = timeout(PATIENCE, stream.read_to_end(&mut got)).await;
    assert!(read.is_ok(), "the connection is still open");
    String::from_utf8_lossy(&got).into_owned()
}

/// The security events, once there are `count` of them: the server writes its line after the client has seen the connection end.
async fn events_of(sink: &common::capture::Sink, count: usize) -> Vec<String> {
    let since = Instant::now();
    while sink.events().len() < count && since.elapsed() < PATIENCE {
        sleep(Duration::from_millis(20)).await;
    }
    let events = sink.events();
    assert_eq!(events.len(), count, "{events:?}");
    events
}

/// The head of a `POST` whose body has `length` bytes.
fn post(path: &str, kind: &str, length: usize, more: &str) -> String {
    format!("POST {path} HTTP/1.1\r\nHost: x\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\n{more}\r\n")
}

/// The answer is the problem of a body that stood still, and says that the connection ends.
fn assert_too_slow(answer: &str, path: &str) {
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((answer, ""));
    assert!(head.starts_with("HTTP/1.1 408"), "{path}: {answer}");
    let lower = head.to_ascii_lowercase();
    assert!(lower.contains("connection: close"), "{path}: {head}");
    assert!(
        lower.contains("x-content-type-options: nosniff"),
        "{path}: {head}"
    );
    let problem: Value = serde_json::from_str(body).unwrap_or_default();
    assert_eq!(problem["code"], "BODY_TOO_SLOW", "{path}: {answer}");
    assert_eq!(problem["instance"], path, "{answer}");
}

#[tokio::test]
async fn headers_that_do_not_arrive_in_time_close_the_connection() {
    with_env(true, |env| async move {
        let services = Services::new(env.offline_services());
        let limit = Duration::from_secs(1);
        let addr = serve(&services, limit, LONG).await;
        let (sink, _guard) = capture().await;
        // Nothing at all, half a header, and the first bytes of HTTP/2 (which a server that guesses the version waits for).
        for sent in [
            "",
            "GET /server/ping HTTP/1.1\r\nHost: x\r\nX-Ha",
            "PRI * H",
        ] {
            let mut stream = TcpStream::connect(addr).await.unwrap();
            let since = Instant::now();
            stream.write_all(sent.as_bytes()).await.unwrap();
            assert_eq!(until_closed(&mut stream).await, "", "{sent:?}");
            assert!(since.elapsed() >= limit / 2, "{sent:?} was closed at once");
        }
        // A byte now and then does not start the time again: the headers as a whole have the limit.
        let (mut read, mut write) = TcpStream::connect(addr).await.unwrap().into_split();
        let drip = tokio::spawn(async move {
            let _ = write
                .write_all(b"GET /server/ping HTTP/1.1\r\nX-Slow: ")
                .await;
            while write.write_all(b"a").await.is_ok() {
                sleep(Duration::from_millis(200)).await;
            }
        });
        let mut got = Vec::new();
        let closed = timeout(PATIENCE, read.read_to_end(&mut got)).await;
        drip.abort();
        assert!(closed.is_ok(), "a dripping client keeps its connection");
        assert!(got.is_empty(), "{}", String::from_utf8_lossy(&got));
        // Each of the four is a security event with the address of the client, and nothing that it sent (issue #1570).
        let events = events_of(&sink, 4).await;
        for line in &events {
            assert!(line.contains("event=slow_client"), "{line}");
            assert!(line.contains("client=127.0.0.1 "), "{line}");
            assert!(!line.contains("X-"), "{line}");
        }
        // A client that goes away in the middle of its headers was not waited for.
        let mut gone = TcpStream::connect(addr).await.unwrap();
        gone.write_all(b"GET /server/ping HTTP/1.1\r\nX-Ha")
            .await
            .unwrap();
        gone.shutdown().await.unwrap();
        until_closed(&mut gone).await;
        sleep(limit + limit / 2).await;
        assert_eq!(sink.events().len(), 4, "{:?}", sink.events());
    })
    .await;
}

#[tokio::test]
async fn a_body_that_stops_half_way_is_refused_wherever_it_is_read() {
    with_env(true, |env| async move {
        let (services, admin) = as_admin(&env).await;
        let addr = serve(&services, LONG, Duration::from_secs(1)).await;
        let bearer = format!("Authorization: Bearer {admin}\r\n");
        let form = "multipart/form-data; boundary=b";
        let part =
            "--b\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.txt\"\r\n\r\nhal";
        let half = "{\"title\": \"ha";
        // The renamed collection: a write to its old key is read before the router sees it.
        let renamed = json!({"to": "posts", "alias_days": 7});
        let uri = "/collections/articles/rename";
        common::api::ok(&services, "POST", uri, &admin, renamed).await;
        let (sink, _guard) = capture().await;
        for (path, kind, sent) in [
            ("/auth/login", "application/json", half),
            ("/files", form, part),
            ("/items/articles", "application/json", half),
        ] {
            let mut stream = TcpStream::connect(addr).await.unwrap();
            let head = post(path, kind, 5_000, &bearer);
            stream.write_all(head.as_bytes()).await.unwrap();
            stream.write_all(sent.as_bytes()).await.unwrap();
            assert_too_slow(&until_closed(&mut stream).await, path);
        }
        // Each is a security event that names the route, and nothing of the body (issue #1570).
        let events = events_of(&sink, 3).await;
        for (line, path) in events
            .iter()
            .zip(["/auth/login", "/files", "/items/articles"])
        {
            assert!(line.contains("event=slow_client"), "{line}");
            assert!(line.contains("client=127.0.0.1 "), "{line}");
            assert!(
                line.contains(&format!("path={path} status=408 code=BODY_TOO_SLOW")),
                "{line}"
            );
            assert!(!line.contains("title"), "{line}");
        }
    })
    .await;
}

#[tokio::test]
async fn a_slow_body_that_keeps_moving_is_read_to_its_end() {
    with_env(true, |env| async move {
        let services = Services::new(env.offline_services());
        let pause = Duration::from_secs(2);
        let addr = serve(&services, LONG, pause).await;
        let mut stream = TcpStream::connect(addr).await.unwrap();
        let body = json!({"email": "nobody@example.com", "password": "wrong"}).to_string();
        let head = post(
            "/auth/login",
            "application/json",
            body.len(),
            "Connection: close\r\n",
        );
        stream.write_all(head.as_bytes()).await.unwrap();
        let since = Instant::now();
        for piece in body.as_bytes().chunks(8) {
            sleep(pause / 4).await;
            stream.write_all(piece).await.unwrap();
        }
        assert!(
            since.elapsed() > pause,
            "the whole took no longer than one pause"
        );
        let answer = until_closed(&mut stream).await;
        // The whole body was read: the refusal is about the password in it.
        assert!(answer.starts_with("HTTP/1.1 401"), "{answer}");
        assert!(answer.contains("INVALID_CREDENTIALS"), "{answer}");
    })
    .await;
}
