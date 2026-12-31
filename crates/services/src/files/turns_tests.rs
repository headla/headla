//! Tests of the turns of the resizes (issue #1072). A file of its own: the closest tests, in `serve_tests.rs`, serve one file at a time and never see
//! two pictures wait for each other.

use super::*;
use futures::FutureExt;

/// Can the turn of a picture of this size be had now?
fn now(turns: &Turns, size: Option<(u32, u32)>) -> Option<OwnedSemaphorePermit> {
    turns.take(size).now_or_never().map(Result::unwrap)
}

#[test]
fn two_small_pictures_are_resized_at_once_and_a_large_one_alone() {
    let turns = Turns::new();
    let small = Some((6000, 4000));
    let (first, second) = (now(&turns, small), now(&turns, small));
    assert!(first.is_some() && second.is_some(), "two of 24 megapixels");
    assert!(now(&turns, Some((1, 1))).is_none(), "never a third");
    drop(first);
    let photo = Some((8064, 6048));
    assert!(
        now(&turns, photo).is_none(),
        "48 megapixels wait for the other"
    );
    drop(second);
    let alone = now(&turns, photo);
    assert!(alone.is_some() && !turns.idle());
    assert!(now(&turns, Some((1, 1))).is_none(), "nothing beside it");
    drop(alone);
    assert!(turns.idle());
}

#[test]
fn a_picture_over_the_limit_or_of_no_known_size_takes_the_whole_turn_and_no_more() {
    let turns = Turns::new();
    for size in [None, Some((65_535, 65_535)), Some((u32::MAX, u32::MAX))] {
        let turn = now(&turns, size);
        assert!(turn.is_some(), "{size:?} never waits for ever");
        assert!(now(&turns, Some((1, 1))).is_none(), "{size:?}");
    }
    assert_eq!(
        share(Some((5200, 5001))),
        26_005_200,
        "over a half: its pixels"
    );
}
