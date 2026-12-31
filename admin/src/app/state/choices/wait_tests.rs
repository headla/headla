//! Tests of the hand-over of a choice's answer. Closest test: `choices_tests.rs` (what the tracker answers) cannot be extended: it
//! has no channel and no caller, and these cover who says a refusal.

use super::{hand_over, oneshot};
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

fn poll<F: Future>(f: &mut std::pin::Pin<&mut F>) -> Poll<F::Output> {
    f.as_mut().poll(&mut Context::from_waker(Waker::noop()))
}

#[test]
fn the_waiting_half_gets_the_value_once_it_is_sent() {
    let (tx, rx) = oneshot::<u8>();
    let mut rx = pin!(rx);
    assert_eq!(poll(&mut rx), Poll::Pending);
    assert!(tx.send(7).is_ok());
    assert_eq!(poll(&mut rx), Poll::Ready(Some(7)));
}

#[test]
fn a_sender_that_goes_away_ends_the_wait_with_no_value() {
    let (tx, rx) = oneshot::<u8>();
    let mut rx = pin!(rx);
    assert_eq!(poll(&mut rx), Poll::Pending);
    drop(tx);
    assert_eq!(poll(&mut rx), Poll::Ready(None));
}

#[test]
fn a_value_sent_to_a_caller_that_left_comes_back() {
    let (tx, rx) = oneshot::<u8>();
    drop(rx);
    assert_eq!(tx.send(7), Err(7));
}

#[test]
fn a_refusal_of_a_later_choice_is_said_even_when_the_caller_got_a_saved_answer() {
    let (tx, _rx) = oneshot();
    let said = hand_over((Ok(()), Some("theme B refused".into())), tx);
    assert_eq!(said.as_deref(), Some("theme B refused"));
}

#[test]
fn the_callers_own_refusal_is_left_to_the_caller() {
    let (tx, _rx) = oneshot();
    let own = || Err("offline".to_string());
    assert_eq!(hand_over((own(), Some("offline".into())), tx), None);
}

#[test]
fn a_caller_that_left_before_the_answer_does_not_hide_its_refusal() {
    // Cancel pressed while the save was on its way: nobody is left to say the refusal.
    let (tx, rx) = oneshot();
    drop(rx);
    let said = hand_over((Err("offline".into()), Some("offline".into())), tx);
    assert_eq!(said.as_deref(), Some("offline"));
    let (tx, rx) = oneshot();
    drop(rx);
    assert_eq!(hand_over((Ok(()), None), tx), None);
}
