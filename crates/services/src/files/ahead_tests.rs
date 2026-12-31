//! Tests of what is read ahead of an upload form (issue #1489). A file of its own: the closest tests, in `intake_tests.rs`, count the bytes of a
//! file that was found; these are about bytes in which nothing is found.

use super::*;
use futures::FutureExt;

/// A body that never ends, in pieces of `size` bytes that are all there at once.
fn endless(size: usize) -> impl Stream<Item = Result<Vec<u8>, Error>> {
    stream::repeat_with(move || Ok(vec![b'a'; size]))
}

#[tokio::test]
async fn a_body_in_which_nothing_is_found_ends_with_an_error_and_one_that_is_read_goes_on() {
    let ahead = Ahead::default();
    let mut body = ahead.of(endless(AHEAD / 4));
    for n in 0..5 {
        assert!(body.next().await.unwrap().is_ok(), "piece {n}");
    }
    assert!(body.next().await.unwrap().is_err(), "a quarter too many");
    let mut body = ahead.of(endless(AHEAD / 4));
    for n in 0..20 {
        ahead.found();
        assert!(body.next().await.unwrap().is_ok(), "piece {n}");
    }
}

#[test]
fn the_reader_looks_at_each_piece_before_it_takes_the_next() {
    let mut body = Ahead::default().of(endless(1));
    let mut now = || body.next().now_or_never().is_some();
    assert_eq!([now(), now(), now(), now()], [true, false, true, false]);
}
