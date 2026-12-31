//! Waiting for a condition, with a timeout (issue #107): the one place the self-test pauses
//! between two looks. A step never waits for a fixed time and hopes the thing has happened by
//! then; it asks for the condition ("the email is in the outbox", "the job is done") and gives up
//! with a message that names it when the limit passes. The wait ends the moment the condition holds,
//! so a fast machine is not slowed down and a loaded one is not failed.

use std::future::Future;
use std::time::{Duration, Instant};

/// How often a condition is looked at.
const POLL: Duration = Duration::from_millis(100);

/// How long a step waits for a job worker (a mail, a webhook delivery) to finish its job: the one limit the
/// integration tests use too (issues #356, #434).
pub use headla_testkit::wait::WORKER;

/// How long a step waits for a page to draw and become still: the admin shell after a sign-in, a management page after a click
/// in the sidebar. A cold build machine took over 45 s to draw the shell after a sign-in (issue #375); a fast machine still
/// ends the wait the moment the page is still.
pub const PAGE_LOAD: Duration = Duration::from_secs(60);

/// Wait until `present` says the element `what` is on the page and then until `still` says the page is still, both within
/// `limit`. The page is not asked whether it is still before the element is there. When the limit passes, the error names
/// what was missing and ends with `state`: what the page shows, so a report tells a slow page from a sign-in form.
pub async fn loaded<P, PF, S, SF, T, TF>(
    what: &str,
    limit: Duration,
    mut present: P,
    mut still: S,
    state: T,
) -> Result<(), String>
where
    P: FnMut() -> PF,
    PF: Future<Output = bool>,
    S: FnMut() -> SF,
    SF: Future<Output = bool>,
    T: FnOnce() -> TF,
    TF: Future<Output = String>,
{
    let start = Instant::now();
    let mut drawn = false;
    loop {
        if !drawn {
            drawn = present().await;
        }
        if drawn && still().await {
            return Ok(());
        }
        if start.elapsed() >= limit {
            let missing = if drawn {
                "the page to be still after "
            } else {
                ""
            };
            let seen = state().await;
            return Err(format!(
                "timed out after {} s waiting for {missing}{what}{seen}",
                limit.as_secs().max(1)
            ));
        }
        tokio::time::sleep(POLL).await;
    }
}

/// Look at `probe` until it gives `Some(value)`, at most `limit`. The error names `what`.
pub async fn until<T, F, Fut>(what: &str, limit: Duration, mut probe: F) -> Result<T, String>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Option<T>>,
{
    let start = Instant::now();
    loop {
        if let Some(found) = probe().await {
            return Ok(found);
        }
        if start.elapsed() >= limit {
            return Err(format!(
                "timed out after {} s waiting for {what}",
                limit.as_secs().max(1)
            ));
        }
        tokio::time::sleep(POLL).await;
    }
}

/// Run `work` for at most `limit`, then `clean` on every path: also when the limit drops `work` half-way. The clean-up stands
/// outside the timed part, so a step that times out still removes what it made (issue #546); `work` records what it made in
/// a place `clean` reads, such as a `Cell` both borrow. The work's fault or the timeout comes first, then the clean-up's fault.
/// The clean-up has a limit of its own, [`CLEAN_LIMIT`], so one that hangs cannot hold the step past its time.
pub async fn then_clean<T>(
    limit: Duration,
    work: impl Future<Output = Result<T, String>>,
    clean: impl Future<Output = Result<(), String>>,
) -> Result<T, String> {
    bounded((limit, CLEAN_LIMIT), work, clean).await
}

/// How long a step's clean-up may take: a few admin calls, which answer in well under a second (issue #729).
pub const CLEAN_LIMIT: Duration = Duration::from_secs(30);

/// [`then_clean`] with the limits of the work and of the clean-up given.
async fn bounded<T>(
    (limit, clean_limit): (Duration, Duration),
    work: impl Future<Output = Result<T, String>>,
    clean: impl Future<Output = Result<(), String>>,
) -> Result<T, String> {
    let secs = |d: Duration| d.as_secs().max(1);
    let done = match tokio::time::timeout(limit, work).await {
        Ok(done) => done,
        Err(_) => Err(format!("did not finish in {} s", secs(limit))),
    };
    let cleaned = match tokio::time::timeout(clean_limit, clean).await {
        Ok(cleaned) => cleaned,
        Err(_) => Err(format!(
            "the clean-up did not finish in {} s",
            secs(clean_limit)
        )),
    };
    let value = done?;
    cleaned.map(|()| value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[tokio::test]
    async fn the_wait_ends_when_the_condition_holds_and_returns_what_was_found() {
        let looks = AtomicU32::new(0);
        let found = until("the third look", Duration::from_secs(5), || async {
            (looks.fetch_add(1, Ordering::SeqCst) == 2).then_some("here")
        })
        .await;
        assert_eq!(found, Ok("here"));
        assert_eq!(looks.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn a_condition_that_never_holds_times_out_and_says_what_it_waited_for() {
        let never: Result<(), String> =
            until("the moon", Duration::from_millis(250), || async { None }).await;
        assert_eq!(
            never,
            Err("timed out after 1 s waiting for the moon".to_string())
        );
    }

    // `loaded` is a second wait beside `until` (an element, then a still page, then the page's state in the error):
    // the closest tests are the two above, which call `until` and cannot reach the still page or the state.
    #[tokio::test]
    async fn a_loaded_page_ends_the_wait_once_the_element_is_there_and_the_page_is_still() {
        let looks = AtomicU32::new(0);
        let stills = AtomicU32::new(0);
        let done = loaded(
            "\"#shell\"",
            Duration::from_secs(5),
            || async { looks.fetch_add(1, Ordering::SeqCst) >= 2 },
            || async { stills.fetch_add(1, Ordering::SeqCst) >= 1 },
            || async { String::from(" (never asked)") },
        )
        .await;
        assert_eq!(done, Ok(()));
        assert_eq!(
            looks.load(Ordering::SeqCst),
            3,
            "no look after the element is there"
        );
        assert_eq!(
            stills.load(Ordering::SeqCst),
            2,
            "the page is not asked before the element"
        );
    }

    #[tokio::test]
    async fn a_page_that_never_draws_the_element_says_so_and_what_it_shows() {
        let never = loaded(
            "\"#shell\"",
            Duration::from_millis(250),
            || async { false },
            || async { true },
            || async { String::from(" (the page is at \"/admin/settings | Sign in\")") },
        )
        .await;
        assert_eq!(
            never,
            Err("timed out after 1 s waiting for \"#shell\" (the page is at \"/admin/settings | Sign in\")".to_string())
        );
    }

    #[tokio::test]
    async fn a_page_that_never_stops_moving_says_it_was_not_still() {
        let moving = loaded(
            "\"#shell\"",
            Duration::from_millis(250),
            || async { true },
            || async { false },
            || async { String::from(" (the page is at \"/admin\")") },
        )
        .await;
        assert_eq!(
            moving,
            Err("timed out after 1 s waiting for the page to be still after \"#shell\" (the page is at \"/admin\")".to_string())
        );
    }

    // `then_clean` bounds a step's work and cleans up after it (issue #546). It sits beside `until` and `loaded`, whose tests
    // above wait for a condition and never run a second future after the limit, so these tests are new.
    #[tokio::test]
    async fn the_clean_up_runs_when_the_limit_drops_the_work_and_sees_what_the_work_made() {
        let made = std::cell::Cell::new(None);
        let removed = std::cell::Cell::new(None);
        let work = async {
            made.set(Some("role-1"));
            tokio::time::sleep(Duration::from_secs(30)).await;
            Ok::<_, String>("finished")
        };
        let clean = async {
            removed.set(made.take());
            Ok(())
        };
        let done = then_clean(Duration::from_millis(50), work, clean).await;
        assert_eq!(done, Err("did not finish in 1 s".to_string()));
        assert_eq!(
            removed.get(),
            Some("role-1"),
            "the clean-up removed what the dropped work made"
        );
    }

    #[tokio::test]
    async fn the_work_fault_comes_first_and_the_clean_up_still_runs() {
        let cleaned = std::cell::Cell::new(false);
        let clean = async {
            cleaned.set(true);
            Err("the clean-up failed".to_string())
        };
        let work = async { Err::<(), _>("the work failed".to_string()) };
        assert_eq!(
            then_clean(Duration::from_secs(5), work, clean).await,
            Err("the work failed".to_string())
        );
        assert!(cleaned.get());
    }

    #[tokio::test]
    async fn a_failed_clean_up_fails_finished_work_and_a_good_one_keeps_its_result() {
        let bad = then_clean(
            Duration::from_secs(5),
            async { Ok::<_, String>(7) },
            async { Err("left a role".to_string()) },
        );
        assert_eq!(bad.await, Err("left a role".to_string()));
        let good = then_clean(
            Duration::from_secs(5),
            async { Ok::<_, String>(7) },
            async { Ok(()) },
        );
        assert_eq!(good.await, Ok(7));
        // A clean-up that never answers (a DELETE that hangs) runs out of its own time and says so, instead of holding the step.
        let hung = bounded(
            (Duration::from_secs(5), Duration::from_millis(50)),
            async { Ok::<_, String>(7) },
            std::future::pending::<Result<(), String>>(),
        );
        assert_eq!(
            hung.await,
            Err("the clean-up did not finish in 1 s".to_string())
        );
        assert_eq!(CLEAN_LIMIT, Duration::from_secs(30));
    }
}
