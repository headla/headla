//! Tests of the reading of a body: how large it may be, the room it takes and the time it has. The closest tests are in
//! `crates/server/tests/held_by_visitors.rs`, over a socket; the merge gate runs only the tests of the crate a mutant is in.

use super::super::caller::sent_by;
use super::*;
use crate::http::holds::Holds;
use axum::http::HeaderMap;
use http_body_util::Full;
use std::future::{pending, ready, Future};

const SHORT: Duration = Duration::from_millis(50);
const LONG: Duration = Duration::from_secs(60);

type End = Option<Result<HeaderMap, std::io::Error>>;

/// A body of so many bytes that ends as `end` says and does not tell its length.
fn unannounced(size: usize, end: impl Future<Output = End> + Send + 'static) -> Body {
    let sent = Full::new(Bytes::from(vec![b'x'; size])).map_err(|never| match never {});
    let sent = sent.with_trailers(end);
    Body::from_stream(Body::new(sent).into_data_stream())
}

fn person() -> Caller {
    Caller {
        user: Some("ada".into()),
        ..Caller::anon()
    }
}

fn token() -> Caller {
    Caller {
        token: Some("t1".into()),
        ..Caller::anon()
    }
}

/// A body of `size` bytes in this room, whoever sends it, sent from `address`.
fn reading(bodies: &Arc<Room>, address: &str, limit: Duration, size: Option<u64>) -> Reading {
    Reading {
        bodies: bodies.clone(),
        visitor_bodies: bodies.clone(),
        small: 0,
        limit,
        address: address.into(),
        length: size,
        held: Arc::default(),
    }
}

/// The code of the refusal of a reading, or how many bytes it gave.
fn told(read: Result<Bytes, NotRead>) -> Result<usize, &'static str> {
    read.map(|b| b.len()).map_err(|e| match e {
        NotRead::Refused(why) => why.code(),
        NotRead::Broken(_) => "broken",
    })
}

#[tokio::test]
async fn a_body_has_the_size_that_its_sender_and_its_route_allow() {
    let few = |mut e: Extensions| {
        e.insert(FewFields);
        e
    };
    const KB: usize = 1024;
    for (extensions, most) in [
        (Extensions::new(), 1024 * KB),
        (sent_by(Caller::anon()), 1024 * KB),
        (sent_by(person()), 10 * 1024 * KB),
        (sent_by(token()), 10 * 1024 * KB),
        (few(Extensions::new()), 64 * KB),
        (few(sent_by(person())), 64 * KB),
    ] {
        for (size, wanted) in [(most, Ok(most)), (most + 1, Err("BODY_TOO_LARGE"))] {
            let sent = whole(&extensions, Body::from(vec![b'x'; size])).await;
            assert_eq!(told(sent), wanted);
            let silent = unannounced(size, ready(None));
            assert_eq!(told(whole(&extensions, silent).await), wanted);
        }
        // The length alone refuses it: nobody waits for a byte.
        let mut extensions = extensions;
        let room = Holds::room(100, 100, SHORT);
        let length = u64::try_from(most + 1).ok();
        extensions.insert(reading(&room, "ip:1", LONG, length));
        let never = Body::from_stream(unannounced(0, pending()).into_data_stream());
        let refused = tokio::time::timeout(LONG / 3, whole(&extensions, never)).await;
        assert_eq!(told(refused.expect("it was read")), Err("BODY_TOO_LARGE"));
        assert_eq!(room.free(), 100);
    }
}

/// Closest test: `one_person_holds_a_half_of_the_room_and_the_others_still_upload` of the uploads, whose share grows with the bytes.
#[tokio::test]
async fn a_body_takes_its_room_before_it_is_read_and_keeps_it_until_the_answer() {
    let room = Holds::room(100, 60, SHORT);
    let read = |mut extensions: Extensions, address: &'static str, size: usize| {
        let room = room.clone();
        async move {
            let kept = reading(&room, address, LONG, None);
            extensions.insert(kept.clone());
            let got = whole(&extensions, Body::from(vec![b'x'; size])).await;
            (kept, extensions, told(got))
        }
    };
    let busy = Err("TEMPORARILY_UNAVAILABLE");
    let (first, extensions, got) = read(Extensions::new(), "ip:1", 40).await;
    assert_eq!((got, room.free()), (Ok(40), 60));
    // Read again, as a body that was read for old keys: only what is more takes room.
    for (size, free) in [(40, 60), (10, 60), (50, 50)] {
        let again = whole(&extensions, Body::from(vec![b'x'; size])).await;
        assert_eq!((told(again), room.free()), (Ok(size), free));
    }
    // The address has a share, and somebody who is signed in has their own, wherever they are.
    // A refusal comes after the patience of the room (SHORT), not at once and not after the 5 seconds of a server.
    let begun = std::time::Instant::now();
    assert_eq!(read(Extensions::new(), "ip:1", 11).await.2, busy);
    let waited = begun.elapsed();
    assert!(
        waited >= SHORT && waited < Duration::from_secs(2),
        "refused after {waited:?}"
    );
    assert_eq!(read(sent_by(Caller::anon()), "ip:1", 11).await.2, busy);
    let ada = read(sent_by(person()), "ip:1", 45).await;
    assert_eq!((ada.2, room.free()), (Ok(45), 5));
    assert_eq!(read(sent_by(person()), "ip:2", 16).await.2, busy);
    assert_eq!(read(Extensions::new(), "ip:3", 6).await.2, busy);
    assert_eq!(read(Extensions::new(), "ip:3", 5).await.2, Ok(5));
    // One copy of the reading keeps the room.
    drop(extensions);
    assert_eq!(room.free(), 5);
    drop(first);
    assert_eq!(room.free(), 55);
    drop(ada);
    assert_eq!(room.free(), 100);
    // Nothing to read takes nothing.
    let none = read(Extensions::new(), "ip:1", 0).await;
    assert_eq!((none.2, room.free()), (Ok(0), 100));
    // A body without a length takes what it may have at most.
    let mut extensions = Extensions::new();
    let large = Holds::room(MAX_VISITOR_BODY_BYTES, MAX_VISITOR_BODY_BYTES, SHORT);
    extensions.insert(reading(&large, "ip:1", LONG, None));
    let silent = whole(&extensions, unannounced(3, ready(None))).await;
    assert_eq!((told(silent), large.free()), (Ok(3), 0));
}

/// Closest test: the one above, about the share of each in one room.
#[tokio::test]
async fn visitors_fill_only_their_own_room_and_signed_in_callers_only_theirs() {
    let (theirs, visitors) = (Holds::room(50, 50, SHORT), Holds::room(50, 50, SHORT));
    let read = |mut extensions: Extensions, address: &'static str| {
        let kept = Reading {
            visitor_bodies: visitors.clone(),
            ..reading(&theirs, address, LONG, None)
        };
        extensions.insert(kept);
        async move {
            let got = whole(&extensions, Body::from(vec![b'x'; 50])).await;
            (extensions, told(got))
        }
    };
    let (full, busy) = (Ok(50), Err("TEMPORARILY_UNAVAILABLE"));
    let flood = read(Extensions::new(), "ip:1").await;
    assert_eq!((flood.1, visitors.free(), theirs.free()), (full, 0, 50));
    assert_eq!(read(sent_by(Caller::anon()), "ip:2").await.1, busy);
    let ada = read(sent_by(person()), "ip:1").await;
    assert_eq!((ada.1, theirs.free()), (full, 0));
    assert_eq!(read(sent_by(token()), "ip:3").await.1, busy);
    drop(flood);
    assert_eq!((visitors.free(), theirs.free()), (50, 0));
    assert_eq!(read(Extensions::new(), "ip:3").await.1, full);
}

/// Closest test: the one above, whose bodies all take room.
#[tokio::test]
async fn a_small_body_takes_no_room_when_it_says_its_length() {
    let holds = Holds::default();
    let numbers = (SMALL, holds.bodies.free(), holds.visitor_bodies.free());
    assert_eq!(numbers, (4096, 67_108_864, 67_108_864));
    // A quarter is one caller's, and no more.
    for room in [&holds.bodies, &holds.visitor_bodies] {
        for (bytes, fits) in [(16_777_216, true), (1, false)] {
            let taken = tokio::time::timeout(SHORT, room.take("user:ada", bytes)).await;
            assert_eq!(taken.is_ok_and(|t| t.map(std::mem::forget).is_ok()), fits);
        }
    }
    let room = Holds::room(100, 100, SHORT);
    for (size, wanted) in [(10, Ok(10)), (11, Err("TEMPORARILY_UNAVAILABLE"))] {
        let full = room.take("ip:9", 100).await.unwrap();
        let mut extensions = Extensions::new();
        extensions.insert(Reading {
            small: 10,
            ..reading(&room, "ip:1", LONG, None)
        });
        let sent = whole(&extensions, Body::from(vec![b'x'; size])).await;
        assert_eq!(told(sent), wanted);
        // One that does not say it may be a large one.
        let silent = whole(&extensions, unannounced(size, ready(None))).await;
        assert_eq!(told(silent), Err("TEMPORARILY_UNAVAILABLE"));
        drop(full);
    }
}

/// Closest test: `a_body_that_stands_still_is_a_408_that_ends_the_connection` of `middleware/slow_body_tests.rs`, about a pause.
#[tokio::test]
async fn a_body_that_keeps_moving_has_a_time_as_a_whole() {
    let room = Holds::room(1000, 1000, SHORT);
    let drip = dripping();
    let mut extensions = Extensions::new();
    let stalled = Stalled::default();
    extensions.insert(stalled);
    extensions.insert(reading(&room, "ip:1", SHORT * 4, Some(1000)));
    let read = tokio::time::timeout(LONG / 3, whole(&extensions, drip)).await;
    let read = read.expect("it goes on for as long as a byte comes");
    assert_eq!(told(read), Err("BODY_TOO_SLOW"));
    assert!(Stalled::is_in(&extensions), "the connection has to end");
    // One that breaks off is no slow one.
    let mut extensions = Extensions::new();
    extensions.insert(Stalled::default());
    let gone = std::io::Error::from(std::io::ErrorKind::ConnectionReset);
    let half = unannounced(3, ready(Some(Err(gone))));
    assert_eq!(told(whole(&extensions, half).await), Err("broken"));
    assert!(!Stalled::is_in(&extensions));
}

/// A byte every few milliseconds, without an end.
fn dripping() -> Body {
    Body::from_stream(futures::stream::unfold((), |()| async {
        tokio::time::sleep(SHORT / 5).await;
        Some((Ok::<_, std::io::Error>(Bytes::from_static(b"x")), ()))
    }))
}
