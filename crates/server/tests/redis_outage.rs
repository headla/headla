//! An outage of Redis is logged once, and so is its recovery (issue #115; OWASP ASVS 5.0.0 V16.3.4:
//! security control failures such as backend TLS failures are logged; OWASP Logging Cheat Sheet,
//! "Which events to log": application errors and system events). Redis is a fake that answers every
//! command with `+PONG`, so the test can stop it and start it again on the same port.

mod common;

use common::capture::capture;
use common::wait::{held, until_async};
use headla_cache::Cache;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::{JoinHandle, JoinSet};

/// Answer each command (a RESP array that starts with a `*`): `+PONG` to `PING`, `+OK` to the
/// rest (the sign-in and the client's information that come first).
async fn answer(mut stream: TcpStream) {
    let mut buf = [0u8; 4096];
    while let Ok(n) = stream.read(&mut buf).await {
        if n == 0 {
            return;
        }
        let text = String::from_utf8_lossy(&buf[..n]).into_owned();
        let replies: String = text
            .split('*')
            .skip(1)
            .map(|c| {
                if c.contains("PING") {
                    "+PONG\r\n"
                } else {
                    "+OK\r\n"
                }
            })
            .collect();
        if stream.write_all(replies.as_bytes()).await.is_err() {
            return;
        }
    }
}

/// A fake Redis on `addr`; aborting the task closes the listener and every connection.
fn fake_redis(listener: TcpListener) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut open = JoinSet::new();
        while let Ok((stream, _)) = listener.accept().await {
            open.spawn(answer(stream));
        }
    })
}

/// Ask `is_up` until it says `want`, for at most 20 seconds.
async fn until(cache: &Cache, want: bool) -> bool {
    until_async(20, || async { held(cache.is_up().await == want) }).await
}

fn count(events: &[String], name: &str) -> usize {
    events
        .iter()
        .filter(|l| l.contains(&format!("event={name}")))
        .count()
}

/// It goes away: many misses, one event, and never the password.
async fn goes_away(cache: &Cache, server: JoinHandle<()>, sink: &common::capture::Sink) {
    server.abort();
    let _ = server.await;
    assert!(until(cache, false).await, "the outage shows");
    for _ in 0..20 {
        assert!(!cache.is_up().await);
    }
    let events = sink.events();
    assert_eq!(count(&events, "sys_connect_fail"), 1, "{events:?}");
    assert_eq!(count(&events, "sys_connect_ok"), 0, "{events:?}");
    assert!(
        events[0].contains("component=redis") && events[0].contains("reason="),
        "{events:?}"
    );
    assert!(
        !sink.text().contains("pw-S3CR3T"),
        "the password is never written: {}",
        sink.text()
    );
}

#[tokio::test]
async fn one_line_when_redis_goes_away_and_one_when_it_comes_back_and_not_one_per_miss() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (sink, _guard) = capture().await;
    let cache = Cache::new(&format!("redis://:pw-S3CR3T@{addr}"), "headla:it:outage:");
    let server = fake_redis(listener);
    assert!(until(&cache, true).await, "the fake Redis answers");
    assert!(
        sink.events().is_empty(),
        "no event while it works: {:?}",
        sink.events()
    );

    goes_away(&cache, server, &sink).await;

    // It comes back on the same port: one event for the recovery.
    let again = fake_redis(TcpListener::bind(addr).await.unwrap());
    assert!(until(&cache, true).await, "the cache uses Redis again");
    for _ in 0..5 {
        assert!(cache.is_up().await);
    }
    let events = sink.events();
    assert_eq!(count(&events, "sys_connect_fail"), 1, "{events:?}");
    assert_eq!(count(&events, "sys_connect_ok"), 1, "{events:?}");

    // A second outage is a second event: one line per outage.
    again.abort();
    let _ = again.await;
    assert!(until(&cache, false).await);
    assert!(!cache.is_up().await);
    assert_eq!(
        count(&sink.events(), "sys_connect_fail"),
        2,
        "{:?}",
        sink.events()
    );
}
