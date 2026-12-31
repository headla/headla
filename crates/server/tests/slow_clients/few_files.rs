//! What a connection does at the end of the limit when the process cannot open one more file or socket (issue #1629): a client that
//! still reads goes on, and one that does not is given up, as at any other time.
//!
//! Closest tests: those of `answers.rs`. They cannot be extended: every test of a program shares its open files, so this one runs in a
//! process of its own, and there it has no room for a database and a server.

use super::PATIENCE;
use headla::connections::ClientStream;
use std::fs::File;
use std::io::ErrorKind;
use std::process::Command;
use std::time::{Duration, Instant};
use tokio::io::{split, AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio::time::timeout;

/// Set in the process that has only a few files.
const INSIDE: &str = "SLOW_CLIENT_WITH_FEW_FILES";
const LIMIT: Duration = Duration::from_secs(1);

/// A client that holds little of what it is sent, and the server's side of its connection, which holds far more.
async fn connection() -> (TcpStream, ClientStream) {
    let server = TcpSocket::new_v4().unwrap();
    server.set_send_buffer_size(200_000).unwrap();
    server.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let listener = server.listen(1).unwrap();
    let client = TcpSocket::new_v4().unwrap();
    client.set_recv_buffer_size(16_000).unwrap();
    let client = client.connect(listener.local_addr().unwrap()).await;
    let mut stream = ClientStream::new(listener.accept().await.unwrap().0);
    stream.give_up_after(LIMIT);
    (client.unwrap(), stream)
}

/// Write until nothing more is taken.
async fn fill(stream: &mut ClientStream) {
    let since = Instant::now();
    while let Ok(sent) = timeout(LIMIT / 5, stream.write(&[7; 4096])).await {
        sent.unwrap();
        assert!(since.elapsed() < PATIENCE, "the client takes everything");
    }
}

async fn at_the_end_of_the_limit() {
    let (mut moving, mut to_moving) = connection().await;
    let (_still, mut to_still) = connection().await;
    let mut files = Vec::new();
    while let Ok(file) = File::open("/dev/null") {
        files.push(file);
        assert!(files.len() < 1000, "there is always one more file");
    }

    fill(&mut to_moving).await;
    // Too little for the system to say that the connection has room again.
    moving.read_exact(&mut [0; 40_000]).await.unwrap();
    let (mut from_moving, mut to_moving) = split(to_moving);
    let since = Instant::now();
    let mut word = [0; 4];
    let both = async {
        tokio::join!(
            biased;
            from_moving.read_exact(&mut word),
            async {
                let sent = to_moving.write(&[7; 1000]).await;
                assert_eq!(sent.expect("a client that reads was given up"), 1000);
                assert!(since.elapsed() > LIMIT / 2, "the system said that there is room");
                moving.write_all(b"more").await.unwrap();
            }
        )
    };
    // A read that was waiting all the time still hears the client.
    let heard = timeout(PATIENCE, both).await;
    heard.expect("the read waits for ever").0.unwrap();
    assert_eq!(&word, b"more");
    // The end of the time asks the read once more, so a read that nobody woke would come back then.
    assert!(since.elapsed() < PATIENCE, "nobody woke the read");

    fill(&mut to_still).await;
    let end = timeout(PATIENCE, to_still.write_all(&[7; 1_000_000])).await;
    let end = end.expect("a client that does not read is waited for");
    assert_eq!(end.map_err(|e| e.kind()), Err(ErrorKind::TimedOut));
}

#[cfg(unix)]
#[test]
fn a_client_is_judged_by_what_it_reads_also_when_no_file_can_be_opened() {
    if std::env::var_os(INSIDE).is_some() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        return runtime.unwrap().block_on(at_the_end_of_the_limit());
    }
    let ran = Command::new("sh")
        .args(["-c", "ulimit -n 64 && exec \"$0\" --exact \"$1\""])
        .arg(std::env::current_exe().unwrap())
        .arg("few_files::a_client_is_judged_by_what_it_reads_also_when_no_file_can_be_opened")
        .env(INSIDE, "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout);
    let errors = String::from_utf8_lossy(&ran.stderr);
    assert!(ran.status.success(), "{said}{errors}");
    assert!(said.contains("1 passed"), "{said}{errors}");
}
