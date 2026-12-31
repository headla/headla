//! How much of a body the outbound client reads (issue #1838). Closest existing test: `unsuitable_addresses.rs`, whose receiver answers
//! without a body; here a raw connection sends a part of a body and then stands still or closes, which no server of the testkit does.

use headla_core::net::hosts::OutboundHosts;
use headla_net::{Client, Reading, Response};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// The longest a call may take: one that waits for the rest of a body that never comes would wait for ever.
const LIMIT: Duration = Duration::from_secs(20);

/// The bytes a store sends: each differs from its neighbours.
fn bytes(count: usize) -> Vec<u8> {
    (0..count).map(|n| (n % 251) as u8).collect()
}

/// The answer read as `reading`, from a server that says the body has `size` bytes, sends the first `sent` of them and then closes the
/// connection or, with `open`, sends nothing more.
async fn read(reading: Reading, size: usize, sent: usize, open: bool) -> Response {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let url = format!("http://{}/", listener.local_addr().expect("an address"));
    let server = async {
        let (mut stream, _) = listener.accept().await.expect("a connection");
        let mut request = [0; 1024];
        let read = stream.read(&mut request).await.expect("a request");
        assert!(read > 0);
        let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {size}\r\n\r\n");
        stream.write_all(head.as_bytes()).await.expect("the head");
        stream.write_all(&bytes(sent)).await.expect("the body");
        open.then_some(stream)
    };
    let client = Client::new(OutboundHosts::Every);
    let call = client.send_within("GET", &url, &[], vec![], |_, _| reading);
    let both = tokio::time::timeout(LIMIT, async { tokio::join!(server, call) });
    let (_stream, answer) = both.await.expect("in time");
    answer.expect("an answer")
}

#[tokio::test]
async fn a_part_of_a_body_is_read_and_nothing_after_it() {
    let part = |skip, len| Reading::Part { skip, len };
    // The rest of the 10 MB never comes: a client that reads on after the part would wait for it.
    let answer = read(part(1000, 1000), 10_000_000, 3000, true).await;
    assert_eq!(answer.body, Ok(bytes(3000)[1000..2000].to_vec()));
    // The body ends inside the part, and before it.
    let answer = read(part(2500, 1000), 3000, 3000, true).await;
    assert_eq!(answer.body, Ok(bytes(3000)[2500..].to_vec()));
    let answer = read(part(4000, 1000), 3000, 3000, true).await;
    assert_eq!(answer.body, Ok(vec![]));
    // The connection breaks inside the part.
    let answer = read(part(1000, 1000), 3000, 1500, false).await;
    assert!(answer.body.is_err(), "{:?}", answer.body);
}

#[tokio::test]
async fn a_whole_body_is_read_up_to_its_limit() {
    let answer = read(Reading::Whole(3000), 3000, 3000, true).await;
    assert_eq!(answer.body, Ok(bytes(3000)));
    let answer = read(Reading::Whole(2999), 3000, 3000, true).await;
    assert!(answer.body.is_err(), "{:?}", answer.body);
}
