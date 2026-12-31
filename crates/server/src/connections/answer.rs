//! The answer that a connection sends now (issue #1859): the slot it holds among the open requests of its address, and how long its client has
//! kept it waiting. The service of the connection says when an answer begins, and the stream what the client takes of it. HTTP/1.1 sends one
//! answer after the other, so there is one at a time.

use axum::response::Response;
use headla_api::files::Unhurried;
use headla_api::http::edge::{ReadLimits, ANSWER_BYTES_A_SECOND, ANSWER_LIMIT};
use headla_services::Slot;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How long the waits of one answer may take together: `limit`, and a second more for each `bytes_a_second` that the client took in.
#[derive(Debug, Clone, Copy)]
pub struct Pace {
    limit: Duration,
    bytes_a_second: u64,
}

impl Default for Pace {
    fn default() -> Pace {
        Pace {
            limit: ANSWER_LIMIT,
            bytes_a_second: ANSWER_BYTES_A_SECOND,
        }
    }
}

impl Pace {
    pub fn of(limits: &ReadLimits) -> Pace {
        Pace {
            limit: limits.answer,
            bytes_a_second: limits.answer_bytes_a_second,
        }
    }

    /// The time for an answer of which `taken` bytes are through.
    fn time(self, taken: u64) -> Duration {
        let millis = taken.saturating_mul(1000) / self.bytes_a_second.max(1);
        self.limit.saturating_add(Duration::from_millis(millis))
    }
}

/// Shared by the stream of a connection and its service.
#[derive(Debug, Clone, Default)]
pub struct Answer(Arc<Mutex<Now>>);

#[derive(Debug, Default)]
struct Now {
    slot: Option<Slot>,
    /// A file, which may take as long as it likes.
    unhurried: bool,
    taken: u64,
    waited: Duration,
}

impl Answer {
    fn now(&self) -> MutexGuard<'_, Now> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `response` is what the connection sends from now on.
    pub fn begins(&self, mut response: Response) -> Response {
        let kept = response.extensions_mut();
        *self.now() = Now {
            slot: kept.remove::<Slot>(),
            unhurried: kept.remove::<Unhurried>().is_some(),
            ..Now::default()
        };
        response
    }

    /// The client took in so many bytes more.
    pub fn took(&self, bytes: usize) {
        let mut now = self.now();
        now.taken = now.taken.saturating_add(bytes as u64);
    }

    /// The connection waited so long for the client.
    pub fn waited(&self, time: Duration) {
        let mut now = self.now();
        now.waited = now.waited.saturating_add(time);
    }

    /// How long the connection may still wait for the client.
    pub fn left(&self, pace: Pace) -> Duration {
        let now = self.now();
        if now.unhurried {
            return Duration::MAX;
        }
        pace.time(now.taken).saturating_sub(now.waited)
    }

    /// Nothing is kept back in the connection. When the body is gone too, the client has all of the answer, or the system has: the slot is free.
    pub fn is_through(&self) {
        let mut now = self.now();
        if now.slot.as_ref().is_some_and(Slot::is_last) {
            now.slot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use headla_services::Slots;

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    /// Closest test: `a_client_that_reads_a_list_slowly_is_cut_after_a_time_that_grows_with_the_answer` of
    /// `crates/server/tests/held_by_visitors.rs`; over a socket nobody knows how much the system holds, so no exact time can be asked for.
    #[test]
    fn the_time_of_an_answer_grows_with_what_the_client_takes_and_begins_again_with_the_next() {
        let answer = Answer::default();
        let real = Pace::of(&ReadLimits::default());
        assert_eq!(answer.left(real), secs(60));
        assert_eq!(answer.left(Pace::default()), secs(60));
        answer.took(32 * 1024 * 3);
        answer.took(16 * 1024);
        assert_eq!(answer.left(real), Duration::from_millis(63_500));
        answer.waited(secs(40));
        answer.waited(secs(20));
        assert_eq!(answer.left(real), Duration::from_millis(3_500));
        answer.waited(secs(9));
        assert_eq!(answer.left(real), Duration::ZERO);
        let _ = answer.begins(Response::new(Body::empty()));
        assert_eq!(answer.left(real), secs(60));
        let mut file = Response::new(Body::empty());
        file.extensions_mut().insert(Unhurried);
        let _ = answer.begins(file);
        answer.waited(secs(10_000));
        assert_eq!(answer.left(real), Duration::MAX);
    }

    /// Closest test: `the_open_requests_of_an_address_are_limited_and_another_address_is_served` of
    /// `crates/server/tests/held_by_visitors.rs`, in which the body and the connection let go at nearly the same time.
    #[test]
    fn a_slot_is_free_when_the_body_is_gone_and_the_connection_holds_nothing_back() {
        let slots = Slots::new(1);
        let answer = Answer::default();
        let mut response = Response::new(Body::empty());
        let of_the_body = slots.take("a").unwrap();
        response.extensions_mut().insert(of_the_body.clone());
        let _ = answer.begins(response);
        answer.is_through();
        drop(of_the_body);
        assert!(slots.take("a").is_none(), "some of it was still to come");
        answer.is_through();
        assert!(slots.take("a").is_some());
    }
}
