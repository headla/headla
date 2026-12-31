//! A connection that stays open after a request: the client may wait for a while before the next one, and leaving it unused is no event,
//! while a further request that stops half way is one (issue #1570).

use super::common::capture::capture;
use super::common::Services;
use super::{events_of, post, serve, until_closed, LONG, PATIENCE};
use headla_testkit::with_env;
use serde_json::json;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

/// One answer of a connection that stays open: read until the length its head names.
async fn one_answer(stream: &mut TcpStream) -> String {
    let mut got = Vec::new();
    let whole = |got: &[u8]| {
        let text = String::from_utf8_lossy(got).to_ascii_lowercase();
        let (head, body) = text.split_once("\r\n\r\n")?;
        let length = head.split("content-length: ").nth(1)?.lines().next()?;
        (body.len() >= length.parse::<usize>().ok()?).then_some(())
    };
    while whole(&got).is_none() {
        let mut piece = [0; 1024];
        let read = timeout(PATIENCE, stream.read(&mut piece)).await;
        let count = read.expect("no answer came").unwrap();
        assert!(count > 0, "closed: {}", String::from_utf8_lossy(&got));
        got.extend_from_slice(&piece[..count]);
    }
    String::from_utf8_lossy(&got).into_owned()
}

#[tokio::test]
async fn a_kept_connection_that_waits_between_two_requests_still_works() {
    with_env(true, |env| async move {
        let services = Services::new(env.offline_services());
        let limit = Duration::from_secs(3);
        let addr = serve(&services, limit, limit).await;
        let (sink, _guard) = capture().await;
        let mut stream = TcpStream::connect(addr).await.unwrap();
        // Together the waits are longer than the limit: each request has the whole time for itself.
        for round in 0..4 {
            let asked = b"GET /server/ping HTTP/1.1\r\nHost: x\r\n\r\n";
            stream.write_all(asked).await.unwrap();
            let answer = one_answer(&mut stream).await;
            assert!(answer.starts_with("HTTP/1.1 200"), "{round}: {answer}");
            sleep(limit / 3).await;
        }
        // The last one has a body, whose bytes are no part of a further request.
        let kind = "application/json";
        let login = json!({"email": "nobody@example.com", "password": "wrong"}).to_string();
        let asked = post("/auth/login", kind, login.len(), "");
        stream.write_all(asked.as_bytes()).await.unwrap();
        stream.write_all(login.as_bytes()).await.unwrap();
        let answer = one_answer(&mut stream).await;
        assert!(answer.starts_with("HTTP/1.1 401"), "{answer}");
        // With no further request the connection does not stay for ever. Every browser leaves its connections so: that is no event.
        assert_eq!(until_closed(&mut stream).await, "");
        sleep(limit / 3).await;
        assert_eq!(sink.events(), Vec::<String>::new());
    })
    .await;
}

/// Closest test: the one above, whose limit is long because it waits several times in it; no case here needs that.
#[tokio::test]
async fn a_further_request_that_stops_half_way_is_an_event_however_its_first_bytes_came() {
    with_env(true, |env| async move {
        let services = Services::new(env.offline_services());
        let limit = Duration::from_secs(2);
        let addr = serve(&services, limit, LONG).await;
        let (sink, _guard) = capture().await;
        const PART: &str = "GET /server/pi";
        let ping = "GET /server/ping HTTP/1.1\r\nHost: x\r\n\r\n".to_owned();
        let login = post("/auth/login", "application/json", 2, "") + "{}";
        let chunked = "POST /auth/login HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n";
        let chunked =
            format!("{chunked}Content-Type: application/json\r\n\r\n2\r\n{{}}\r\n0\r\n\r\n");
        // After a pause, and in one piece with the request before it, whatever kind of body that one has (issue #1570).
        let cases = [
            (&ping, "", PART),
            (&ping, PART, ""),
            (&login, PART, ""),
            (&chunked, PART, ""),
        ];
        for (count, (whole, with_it, later)) in cases.into_iter().enumerate() {
            let mut stream = TcpStream::connect(addr).await.unwrap();
            let sent = format!("{whole}{with_it}");
            stream.write_all(sent.as_bytes()).await.unwrap();
            one_answer(&mut stream).await;
            sleep(limit / 4).await;
            stream.write_all(later.as_bytes()).await.unwrap();
            assert_eq!(until_closed(&mut stream).await, "", "{whole}");
            let events = events_of(&sink, count + 1).await;
            assert!(events[count].contains("event=slow_client"), "{events:?}");
        }
    })
    .await;
}
