//! The uploads that are being read hold a fixed amount of memory together (issue #1489; OWASP ASVS 5.0.0 V5.2.1, V15.2.2), seen from outside.
//!
//! New file: the closest tests, in `files_before_reading.rs`, are about a caller who may not upload and never fill the room; the numbers of the
//! room are tested in `crates/services/src/files/intake_tests.rs`, without a connection.

mod common;

use common::api::{as_admin, as_admin_and_author};
use common::uploads::{picture, upload};
use common::{socket, Services};
use headla::libs::core::Caller;
use headla_services::files::Share;
use headla_testkit::with_env;
use serde_json::json;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};

/// The uploads that can begin with the default limits: 128 MiB, of which each takes 512 KiB before its first byte.
const FIT: usize = 256;

/// Begin as many uploads of `person` as fit now.
async fn fill_as(s: &Services, person: &str) -> Vec<Share> {
    let caller = Caller::system(Some(person.into()));
    let mut begun = vec![];
    while begun.len() <= FIT {
        // No time at all: only one that finds room begins.
        let Ok(share) = timeout(Duration::ZERO, s.files.begin(&caller)).await else {
            break;
        };
        begun.push(share.unwrap());
    }
    begun
}

/// Begin as many uploads as fit now. One person has a half of the room, so it takes two.
async fn fill(s: &Services) -> Vec<Share> {
    let mut begun = fill_as(s, "ada").await;
    begun.extend(fill_as(s, "grace").await);
    begun
}

/// Wait until `fits` holds for the number of uploads that can begin.
async fn until(s: &Services, fits: impl Fn(usize) -> bool) {
    let seen = async {
        while !fits(fill(s).await.len()) {
            sleep(Duration::from_millis(20)).await;
        }
    };
    let what = "the room does not change as it should";
    timeout(Duration::from_secs(20), seen).await.expect(what);
}

/// The head of an upload whose form has nine million bytes.
fn head(token: &str) -> String {
    format!(
        "POST /files HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: multipart/form-data; boundary=x\r\nContent-Length: 9000000\r\n\r\n"
    )
}

#[tokio::test]
async fn an_upload_without_room_waits_and_is_refused_with_retry_after_when_it_waited_too_long() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let others = fill(&s).await;
        assert_eq!(others.len(), FIT);
        let bytes = picture();
        let refused = upload(&s, &admin, "a.png", &bytes).await;
        assert_eq!(
            (refused.status, refused.header("retry-after").as_str()),
            (503, "5")
        );
        assert_eq!(refused.json()["code"], json!("TEMPORARILY_UNAVAILABLE"));
        let (up, ()) = tokio::join!(upload(&s, &admin, "a.png", &bytes), async {
            sleep(Duration::from_millis(500)).await;
            drop(others);
        });
        assert_eq!(up.status, 200, "{}", up.json());
        assert_eq!(fill(&s).await.len(), FIT, "both gave their shares back");
    })
    .await;
}

/// A new test: the closest, `an_upload_without_room_waits_and_is_refused_with_retry_after_when_it_waited_too_long`, fills the whole room, so it
/// cannot show that the others still upload (issue #1612).
#[tokio::test]
async fn the_uploads_of_one_person_leave_room_for_the_others_whatever_token_they_use() {
    with_env(true, |env| async move {
        let (s, admin, author) = as_admin_and_author(&env).await;
        let person = s.auth.authenticate(Some(&admin), None).await.unwrap();
        let system = Caller::system(person.user.clone());
        let made = s.api_tokens.create("Script", "author", None, &system).await;
        let token = made.unwrap().secret;
        let own = fill_as(&s, person.user.as_deref().unwrap()).await;
        assert_eq!(own.len(), FIT / 2);
        let bytes = picture();
        let (session, script, other) = tokio::join!(
            upload(&s, &admin, "a.png", &bytes),
            upload(&s, &token, "a.png", &bytes),
            upload(&s, &author, "a.png", &bytes),
        );
        let answers = [session.status, script.status, other.status];
        assert_eq!(answers, [503, 503, 200]);
        drop(own);
        for token in [&admin, &token] {
            assert_eq!(upload(&s, token, "a.png", &bytes).await.status, 200);
        }
    })
    .await;
}

#[tokio::test]
async fn an_upload_whose_client_goes_away_gives_its_share_back() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let addr = socket::serve(s.clone()).await;
        let mut stream = TcpStream::connect(addr).await.unwrap();
        let part =
            "--x\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.txt\"\r\n\r\n";
        stream.write_all(head(&admin).as_bytes()).await.unwrap();
        stream.write_all(part.as_bytes()).await.unwrap();
        stream.write_all(&vec![b'a'; 2_000_000]).await.unwrap();
        // Two million bytes and what is read ahead: five of the shares an upload begins with.
        until(&s, |fit| fit <= FIT - 5).await;
        let silent = timeout(Duration::from_millis(50), stream.read_u8()).await;
        assert!(silent.is_err(), "the upload is still being read");
        drop(stream);
        until(&s, |fit| fit == FIT).await;
    })
    .await;
}

/// The reader of the form keeps every byte until it finds the first field, so a body with none is not read to its end.
#[tokio::test]
async fn a_body_that_is_no_form_is_refused_before_all_of_it_is_read() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let addr = socket::serve(s.clone()).await;
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(head(&admin).as_bytes()).await.unwrap();
        // One byte more than what is read ahead (512 KiB); the rest of the nine million never comes.
        let ahead = vec![b'a'; 512 * 1024 + 1];
        stream.write_all(&ahead).await.unwrap();
        let mut got = [0; 12];
        let read = timeout(Duration::from_secs(20), stream.read_exact(&mut got)).await;
        read.expect("the server reads on").unwrap();
        assert_eq!(String::from_utf8_lossy(&got), "HTTP/1.1 400");
        until(&s, |fit| fit == FIT).await;
    })
    .await;
}
