//! Tests of the shares of the room for copies that are not kept (issue #1579). A file of its own: the closest test,
//! `a_slow_reader_leaves_room_for_others_and_a_refused_copy_is_not_made` (serve_copies_tests.rs), resizes a picture for each answer and cannot see
//! what is remembered of a caller.

use super::*;

#[test]
fn a_caller_fills_a_quarter_of_the_room_to_the_byte_and_is_then_forgotten() {
    let one = CHUNK + 1;
    let room = Unkept::new(8 * one);
    let take = |who, bytes| room.content(vec![0; bytes as usize], who);
    let first = take("a", one).unwrap();
    assert!(room.fits("a", one) && !room.fits("a", one + 1));
    assert!(take("a", one + 1).is_err(), "a byte over the share");
    let second = take("a", one).unwrap();
    assert!(!room.fits("a", one) && take("a", one).is_err());
    assert!(room.fits("a", CHUNK), "a chunk needs no room");
    // Who holds nothing may pass the share with one copy, as far as there is room.
    assert!(room.fits("b", 6 * one) && !room.fits("b", 6 * one + 1));
    drop(first);
    assert_eq!(room.held.lock().unwrap().get("a"), Some(&one));
    drop(second);
    assert!(room.held.lock().unwrap().is_empty(), "nobody is remembered");
}
