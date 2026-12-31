//! An answer that its client reads slowly (issue #1859): the time it may take as a whole, and the slot that it holds among the open requests of
//! its address until the client has all of it.

use super::common::api::as_admin;
use super::common::large_file::large_file;
use super::{announce, answer, serve, PATIENCE};
use headla_api::http::edge::ReadLimits;
use headla_api::Edge;
use headla_core::TrustedProxies;
use headla_services::Slots;
use headla_testkit::{with_env, Env};
use serde_json::Value;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

/// Articles whose texts are more than the sockets of a connection hold: 24 MB.
async fn long_articles(env: &Env) {
    let long = "insert into articles (title, slug, body, status) \
                select 'Long ' || n, 'long-' || n, repeat('0123456789abcdef', 50000), 'published' from generate_series(1, 30) n";
    sqlx::query(long).execute(&env.db.pool).await.unwrap();
}

/// How many bytes come when the client reads `piece` bytes ten times a second, and whether the connection ended as it should.
async fn read_slowly(addr: SocketAddr, request: &str, piece: usize) -> (usize, bool) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let (mut got, mut bytes) = (0, vec![0; piece]);
    loop {
        sleep(Duration::from_millis(100)).await;
        let read = timeout(PATIENCE, stream.read(&mut bytes)).await;
        match read.expect("nothing comes, and the connection stays") {
            Ok(0) => return (got, true),
            Ok(n) => got += n,
            Err(_) => return (got, false),
        }
    }
}

/// Closest test: `a_client_that_reads_its_answer_a_little_at_a_time_gets_all_of_it` of `slow_clients/answers.rs`, whose limit is that on a
/// pause; its client reads as this one does and is served.
#[tokio::test]
async fn a_client_that_reads_a_list_slowly_is_cut_after_a_time_that_grows_with_the_answer() {
    with_env(true, |env| async move {
        long_articles(&env).await;
        let file = large_file(&env).await;
        let bearer = file.request.split("Authorization: ").nth(1).unwrap();
        let bearer = bearer.lines().next().unwrap();
        let get = |path: &str| {
            format!("GET {path} HTTP/1.1\r\nHost: x\r\nAuthorization: {bearer}\r\nConnection: close\r\n\r\n")
        };
        let whole = 24_000_000;
        let within = |bytes_a_second| {
            let mut edge = Edge::standard(&file.services);
            edge.read_limits = ReadLimits {
                answer: Duration::from_secs(1),
                answer_bytes_a_second: bytes_a_second,
                ..ReadLimits::default()
            };
            serve(&file.services, edge)
        };
        // The client reads about 4 MB a second: too little for the first server, enough for the second.
        let strict = within(40_000_000).await;
        let list = get("/items/articles?limit=100");
        let (got, _) = read_slowly(strict, &list, 400_000).await;
        assert!(got < whole, "the whole list came: {got}");
        // A download has no time as a whole.
        let (got, ended) = read_slowly(strict, &file.request, 400_000).await;
        assert!(ended && got > file.bytes.len(), "{got} bytes of the file");
        let fair = within(400_000).await;
        for path in ["/items/articles?limit=100", "/export/articles?format=csv"] {
            let (got, ended) = read_slowly(fair, &get(path), 400_000).await;
            assert!(ended && got > whole, "{path}: {got} bytes");
        }
    })
    .await;
}

/// Closest test: `an_address_has_so_many_open_requests_and_the_others_are_served` of `crates/api/tests/open_requests.rs`, without a
/// connection, which can hold an answer long after its body is gone.
#[tokio::test]
async fn the_open_requests_of_an_address_are_limited_and_another_address_is_served() {
    with_env(true, |env| async move {
        long_articles(&env).await;
        let (services, admin) = as_admin(&env).await;
        let mut edge = Edge::standard(&services);
        edge.holds.requests = Arc::new(Slots::new(2));
        edge.proxies = Arc::new(TrustedProxies::parse("127.0.0.0/8").unwrap());
        let addr = serve(&services, edge).await;
        let from = |client: &str| {
            format!("Authorization: Bearer {admin}\r\nX-Forwarded-For: {client}\r\n")
        };
        let get = |path: &str, client: &str| {
            format!("GET {path} HTTP/1.1\r\nHost: x\r\n{}\r\n", from(client))
        };
        // One client that has sent a part of its body, and one that reads nothing of a long list: the body of that answer is gone from the
        // server at once, and its bytes are still there.
        let more = format!("{}Content-Length: 500\r\n", from("198.51.100.7"));
        let sends = announce(addr, ("POST", "/auth/login"), &more).await;
        let mut reads = TcpStream::connect(addr).await.unwrap();
        let list = get("/items/articles?limit=100", "198.51.100.7");
        reads.write_all(list.as_bytes()).await.unwrap();
        reads.read_exact(&mut [0; 1000]).await.unwrap();
        let ask = |client: &'static str| {
            let more = from(client);
            async move {
                let mut stream = announce(addr, ("GET", "/server/info"), &more).await;
                answer(&mut stream).await
            }
        };
        let (status, head, problem) = ask("198.51.100.7").await;
        assert_eq!(
            (status, &problem["code"]),
            (429, &"TOO_MANY_OPEN_REQUESTS".into())
        );
        assert!(head.contains("retry-after: 5"), "{head}");
        assert_eq!(ask("198.51.100.8").await.0, 200, "another address");
        // The list is read to its end, and the connection stays for a further request: it holds no place meanwhile.
        let mut rest = vec![0; 1_000_000];
        let mut got = 0;
        while got < 24_000_000 {
            got += timeout(PATIENCE, reads.read(&mut rest))
                .await
                .unwrap()
                .unwrap();
        }
        served(|| ask("198.51.100.7")).await;
        // A client that goes away gives its place back too.
        let mut again = TcpStream::connect(addr).await.unwrap();
        again.write_all(list.as_bytes()).await.unwrap();
        again.read_exact(&mut [0; 1000]).await.unwrap();
        assert_eq!(ask("198.51.100.7").await.0, 429);
        drop((again, sends));
        served(|| ask("198.51.100.7")).await;
        drop(reads);
    })
    .await;
}

/// Ask until the answer is 200: the server learns of the end of a connection a moment later than the client.
async fn served<F: std::future::Future<Output = (u16, String, Value)>>(ask: impl Fn() -> F) {
    let since = Instant::now();
    loop {
        let (status, _, problem) = ask().await;
        if status == 200 {
            return;
        }
        assert!(
            since.elapsed() < PATIENCE,
            "the place is still taken: {problem}"
        );
        sleep(Duration::from_millis(50)).await;
    }
}
