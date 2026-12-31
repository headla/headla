//! A client that reads its answer too slowly (issue #1562): one that takes in nothing of it for longer than the limit is disconnected, and
//! one that keeps reading, however little at a time, gets all of it.

use super::common::large_file::{large_file, read_after};
use super::{serve_within, LONG, PATIENCE};
use headla_api::http::edge::ReadLimits;
use headla_testkit::with_env;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

/// Limits of which only the one on an answer that stands still can be met.
fn answer_within(answer_pause: Duration) -> ReadLimits {
    ReadLimits {
        headers: LONG,
        body_pause: LONG,
        answer_pause,
        ..ReadLimits::default()
    }
}

/// Issue #1562. Closest test: `a_body_that_stops_half_way_is_refused_wherever_it_is_read`, whose client stops sending and gets an answer;
/// here the answer itself stands still, so none can be read.
#[tokio::test]
async fn a_client_that_does_not_read_its_answer_is_disconnected() {
    with_env(true, |env| async move {
        let file = large_file(&env).await;
        let limit = Duration::from_secs(1);
        let addr = serve_within(&file.services, answer_within(limit)).await;
        let stream = TcpStream::connect(addr).await.unwrap();
        let (got, end) = read_after(stream, &file.request, limit * 4).await;
        assert!(got < file.bytes.len(), "the whole file came: {got}");
        // Reset, so the system does not keep what it still holds for a client that never takes it.
        let reset = end.map_err(|e| e.kind());
        assert_eq!(reset, Err(std::io::ErrorKind::ConnectionReset));
    })
    .await;
}

/// Issue #1562. Closest test: `a_slow_body_that_keeps_moving_is_read_to_its_end`, the same rule for the other direction. The steps are far
/// smaller than what the system waits for before it says that a socket has room again, which must not count against the client.
#[tokio::test]
async fn a_client_that_reads_its_answer_a_little_at_a_time_gets_all_of_it() {
    with_env(true, |env| async move {
        let file = large_file(&env).await;
        let limit = Duration::from_secs(2);
        let addr = serve_within(&file.services, answer_within(limit)).await;
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(file.request.as_bytes()).await.unwrap();
        let mut got = Vec::new();
        let since = Instant::now();
        while since.elapsed() < limit * 4 {
            sleep(limit / 10).await;
            let mut piece = vec![0; 100_000];
            stream.read_exact(&mut piece).await.unwrap();
            got.extend(piece);
        }
        let rest = timeout(PATIENCE, stream.read_to_end(&mut got)).await;
        rest.expect("the rest does not come").unwrap();
        assert!(got.ends_with(&file.bytes), "{} bytes came", got.len());
    })
    .await;
}
