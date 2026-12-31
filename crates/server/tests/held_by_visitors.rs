//! What one visitor can hold open and in memory (issue #1859; OWASP ASVS 5.0.0 V15.2.2): the size of a body by who sends it, the rooms that
//! bodies share, the open requests of one address, and the open connections of the server.
//!
//! Closest tests: those of `slow_clients.rs`, about how long one client may take, and those of `files_room.rs`, about the room of the
//! uploads. They cannot be extended: here the numbers of the edge are small ones, and most clients are quick and many.

#[path = "held_by_visitors/answers.rs"]
mod answers;
mod common;

use common::api::as_admin;
use common::Services;
use headla_api::Edge;
use headla_testkit::with_env;
use serde_json::Value;
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

/// Longest a test waits for the server.
const PATIENCE: Duration = Duration::from_secs(20);

/// Serve `services` on a free port with this edge; the address.
async fn serve(services: &Services, edge: Edge) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(headla::connections::serve(listener, services.clone(), edge));
    addr
}

/// Send the head of a request whose JSON body has `length` bytes, and nothing of the body.
async fn announce(addr: SocketAddr, (method, path): (&str, &str), more: &str) -> TcpStream {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\nConnection: close\r\n{more}\r\n"
    );
    stream.write_all(head.as_bytes()).await.unwrap();
    stream
}

/// The status and the problem that come back until the server ends the connection. Not checked against the OpenAPI document on purpose:
/// these tests read refusals.
async fn answer(stream: &mut TcpStream) -> (u16, String, Value) {
    let mut got = Vec::new();
    let read = timeout(PATIENCE, stream.read_to_end(&mut got)).await;
    assert!(read.is_ok(), "the server still waits");
    let text = String::from_utf8_lossy(&got).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = head.split(' ').nth(1).and_then(|s| s.parse().ok());
    let problem = serde_json::from_str(body).unwrap_or_default();
    (status.unwrap_or(0), head.to_ascii_lowercase(), problem)
}

/// The writes that `access_matrix.table` opens to a visitor: the method and a path of each.
fn open_writes() -> Vec<(&'static str, &'static str)> {
    let table = include_str!("access_matrix.table");
    let writes = table.lines().filter_map(|line| {
        let mut cells = line.split('|').map(str::trim);
        let (method, route) = cells.next()?.split_once(' ')?;
        let visitor = cells.next()?.split(' ').next()?;
        let open = method != "GET" && !line.starts_with('#') && !matches!(visitor, "401" | "403");
        let path = cells.next().filter(|p| !p.is_empty()).unwrap_or(route);
        open.then_some((method, path))
    });
    writes.collect()
}

#[tokio::test]
async fn a_large_body_is_refused_before_it_is_read_by_who_sends_it() {
    with_env(true, |env| async move {
        let (services, admin) = as_admin(&env).await;
        let mut edge = Edge::standard(&services);
        // Who waits for the body gets another answer.
        edge.read_limits.body_pause = Duration::from_secs(1);
        let addr = serve(&services, edge).await;
        let writes = open_writes();
        assert!(writes.len() >= 10, "{writes:?}");
        let few: Vec<_> = writes.iter().map(|w| (*w, "", 64 * 1024)).collect();
        let bearer = format!("Authorization: Bearer {admin}\r\n");
        let others = [
            (("POST", "/items/articles"), "", 1024 * 1024),
            (
                ("POST", "/items/articles"),
                bearer.as_str(),
                10 * 1024 * 1024,
            ),
            (("POST", "/roles"), bearer.as_str(), 10 * 1024 * 1024),
            // Signed in or not, a sign-in has a few fields.
            (("POST", "/auth/login"), bearer.as_str(), 64 * 1024),
        ];
        for (route, more, most) in few.into_iter().chain(others) {
            // One byte more than the limit is refused; the limit itself is waited for.
            for (length, status, code) in [
                (most + 1, 413, "BODY_TOO_LARGE"),
                (most, 408, "BODY_TOO_SLOW"),
            ] {
                let more = format!("{more}Content-Length: {length}\r\n");
                let mut stream = announce(addr, route, &more).await;
                let (got, _, problem) = answer(&mut stream).await;
                assert_eq!(
                    (got, &problem["code"]),
                    (status, &code.into()),
                    "{route:?} {length}"
                );
            }
        }
    })
    .await;
}

/// Closest test: `a_slow_body_that_keeps_moving_is_read_to_its_end` of `slow_clients.rs`: there the pauses count, here the whole.
#[tokio::test]
async fn a_body_that_comes_byte_by_byte_is_cut_and_an_upload_is_not() {
    with_env(true, |env| async move {
        let (services, admin) = as_admin(&env).await;
        let mut edge = Edge::standard(&services);
        let limit = Duration::from_secs(2);
        edge.read_limits.body = limit;
        let addr = serve(&services, edge).await;
        let stream = announce(addr, ("POST", "/auth/login"), "Content-Length: 5000\r\n").await;
        let (mut read, mut write) = stream.into_split();
        let since = Instant::now();
        let drip = tokio::spawn(async move {
            while write.write_all(b" ").await.is_ok() {
                sleep(limit / 20).await;
            }
        });
        let mut got = Vec::new();
        let ended = timeout(PATIENCE, read.read_to_end(&mut got)).await;
        drip.abort();
        assert!(ended.is_ok(), "a dripping client keeps its connection");
        let got = String::from_utf8_lossy(&got).into_owned();
        assert!(got.starts_with("HTTP/1.1 408") && got.contains("BODY_TOO_SLOW"), "{got}");
        assert!(got.to_ascii_lowercase().contains("connection: close"), "{got}");
        assert!(since.elapsed() >= limit, "cut before its time");
        // An upload that takes longer than that goes on.
        let form = "--b\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.txt\"\r\n\r\nslow words\r\n--b--\r\n";
        let mut stream = TcpStream::connect(addr).await.unwrap();
        let head = format!(
            "POST /files HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {admin}\r\nConnection: close\r\nContent-Type: multipart/form-data; boundary=b\r\nContent-Length: {}\r\n\r\n",
            form.len()
        );
        stream.write_all(head.as_bytes()).await.unwrap();
        let since = Instant::now();
        for piece in form.as_bytes().chunks(form.len().div_ceil(8)) {
            sleep(limit / 5).await;
            stream.write_all(piece).await.unwrap();
        }
        assert!(since.elapsed() > limit, "the upload was no slow one");
        let (status, head, body) = answer(&mut stream).await;
        assert_eq!(status, 200, "{head} {body}");
    })
    .await;
}

/// Closest test: `a_kept_connection_that_waits_between_two_requests_still_works` of `slow_clients/kept.rs`, with one connection.
#[tokio::test]
async fn a_connection_beyond_the_limit_waits_until_another_ends() {
    with_env(true, |env| async move {
        let services = Services::new(env.offline_services());
        let mut edge = Edge::standard(&services);
        edge.holds.connections = Some(2);
        let addr = serve(&services, edge).await;
        let first = TcpStream::connect(addr).await.unwrap();
        let _second = TcpStream::connect(addr).await.unwrap();
        // The system takes the third client, and the server does not.
        let mut third = announce(addr, ("GET", "/server/ping"), "").await;
        let early = timeout(Duration::from_secs(1), third.read_u8()).await;
        assert!(early.is_err(), "there was a third connection");
        drop(first);
        let (status, head, _) = answer(&mut third).await;
        assert_eq!(status, 200, "{head}");
    })
    .await;
}
