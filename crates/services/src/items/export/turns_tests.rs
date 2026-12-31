//! The turns of the exports (issue #1583) with the clock of the test. The closest tests are those of `auth/password_turns_tests.rs`, about
//! turns of their own kind: a password never waits for a second turn. The turns around real reads are in `crates/services/tests/export.rs`.

use super::*;
use futures::future::join_all;
use tokio::time::{sleep, timeout, Instant};

#[tokio::test(start_paused = true)]
async fn a_first_batch_waits_ten_seconds_for_its_turn_and_a_later_one_as_long_as_it_takes() {
    let turns = Turns::new();
    let visitor = &Caller::anon();
    let taken = turns.first(visitor).await;
    assert!(taken.is_ok(), "one at once");
    let started = Instant::now();
    assert_eq!(turns.first(visitor).await.err(), Some(ApiError::Busy(10)));
    assert_eq!(started.elapsed().as_secs(), 10);
    let person = &Caller::system(Some("ann".into()));
    let own = join_all((0..3).map(|_| turns.first(person))).await;
    assert!(own.iter().all(Result::is_ok), "no visitor takes these");
    assert_eq!(turns.first(person).await.err(), Some(ApiError::Busy(10)));
    let hour = Duration::from_secs(3600);
    let free = async {
        sleep(hour).await;
        drop(taken);
    };
    let (later, ()) = tokio::join!(timeout(hour * 2, turns.next(visitor)), free);
    assert!(matches!(later, Ok(Ok(_))), "it had the turn that came free");
    drop(later);
    assert!(turns.first(visitor).await.is_ok());
}
