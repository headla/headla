//! A file larger than what two sockets hold between them, and a client that asks for it and stops reading (issue #1562).

use super::uploads::{upload, with_memory_store};
use super::{access_token, Services};
use headla_testkit::{Env, ADMIN_PW};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::{sleep, timeout};

/// A stored file, and the request that asks for it over a socket.
pub struct LargeFile {
    pub services: Services,
    pub request: String,
    pub bytes: Vec<u8>,
}

/// 24 MB of numbered lines: Linux keeps at most about 4 MB for the sender and 6 MB for the reader of a connection.
pub async fn large_file(env: &Env) -> LargeFile {
    let bytes: Vec<u8> = (0..1_500_000)
        .flat_map(|n| format!("{n:015}\n").into_bytes())
        .collect();
    let (services, _) = with_memory_store(env);
    let admin = access_token(&services, "admin@example.com", ADMIN_PW).await;
    let up = upload(&services, &admin, "lines.txt", &bytes).await;
    assert_eq!(up.status, 200, "{}", up.json());
    let id = up.json()["data"]["id"].as_i64().unwrap();
    let request = format!(
        "GET /assets/{id} HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {admin}\r\nConnection: close\r\n\r\n"
    );
    LargeFile {
        services,
        request,
        bytes,
    }
}

/// Ask for the file, read nothing for `wait`, and then everything that still comes: how many bytes that is, and how the
/// connection ended.
pub async fn read_after<S>(
    mut stream: S,
    request: &str,
    wait: Duration,
) -> (usize, std::io::Result<usize>)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    stream.write_all(request.as_bytes()).await.unwrap();
    sleep(wait).await;
    let mut got = Vec::new();
    let end = timeout(Duration::from_secs(20), stream.read_to_end(&mut got)).await;
    (got.len(), end.expect("the connection is still open"))
}
