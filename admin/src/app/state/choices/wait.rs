//! How a caller that waits for a choice gets its answer (issue #1243). The save and its settling run in a task that outlives the
//! caller, so a caller that leaves (Cancel, another page, another language) never strands the tracker; the answer is handed over
//! through a one-shot channel, and a refusal nobody is waiting for is said by the task.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

/// What the answer to a choice holds: the answer to its own save, and the refusal the tracker says for the page.
pub type Settled = (Result<(), String>, Option<String>);

#[derive(Default)]
struct Slot<T> {
    value: Option<T>,
    sender_gone: bool,
    waker: Option<Waker>,
}

/// The sending half: gives the one value to the waiting half.
pub struct Sender<T>(Rc<RefCell<Slot<T>>>);

/// The waiting half: ends with the value, or with none when the sender went away without one.
pub struct Receiver<T>(Rc<RefCell<Slot<T>>>);

/// A channel for one value.
pub fn oneshot<T>() -> (Sender<T>, Receiver<T>) {
    let slot = Rc::new(RefCell::new(Slot {
        value: None,
        sender_gone: false,
        waker: None,
    }));
    (Sender(slot.clone()), Receiver(slot))
}

impl<T> Sender<T> {
    /// Hand the value over. Gives it back when the waiting half is gone.
    pub fn send(self, value: T) -> Result<(), T> {
        if Rc::strong_count(&self.0) < 2 {
            return Err(value);
        }
        self.0.borrow_mut().value = Some(value);
        Ok(())
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        let mut slot = self.0.borrow_mut();
        slot.sender_gone = true;
        if let Some(waker) = slot.waker.take() {
            waker.wake();
        }
    }
}

impl<T> Future for Receiver<T> {
    type Output = Option<T>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<T>> {
        let mut slot = self.0.borrow_mut();
        if let Some(value) = slot.value.take() {
            return Poll::Ready(Some(value));
        }
        if slot.sender_gone {
            return Poll::Ready(None);
        }
        slot.waker = Some(cx.waker().clone());
        Poll::Pending
    }
}

/// Give the caller its answer and return what the task still has to say. The refusal of another choice is always said: the caller
/// knows only its own error. The caller's own refusal is said here only when the caller is gone and cannot say it.
pub fn hand_over(settled: Settled, caller: Sender<Result<(), String>>) -> Option<String> {
    let (result, refusal) = settled;
    let own = result.clone().err();
    match caller.send(result) {
        Ok(()) => refusal.filter(|why| own.as_ref() != Some(why)),
        Err(_) => refusal.or(own).filter(|why| !why.is_empty()),
    }
}

#[cfg(test)]
#[path = "wait_tests.rs"]
mod tests;
