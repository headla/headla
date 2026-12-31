//! What a stop cuts of a start and what it waits for (issue #1690). The closest test, `a_stop_while_demo_content_is_added_still_shows_logins_that_work`
//! in `tests/stopping.rs`, runs the binary, where the moment after the demo content cannot be held.

use super::*;
use std::cell::RefCell;
use std::future::{pending, ready};
use std::time::Duration;

/// Let the other side of a `select!` run for a moment.
async fn moment() {
    tokio::time::sleep(Duration::from_millis(20)).await;
}

/// What [`unless_asked`] gives, within a time limit: a stop that waits for ever fails the test.
async fn stopped<T>(
    start: impl Future<Output = Result<T, String>>,
    whole: &Whole,
) -> Result<Option<T>, String> {
    // The signal comes while `start` is at its first wait.
    let mut asked = Box::pin(tokio::time::sleep(Duration::from_millis(5)));
    let limit = Duration::from_secs(10);
    let given = tokio::time::timeout(limit, unless_asked(&mut asked, start, whole)).await;
    given.expect("the stop comes to an end")
}

#[tokio::test]
async fn a_stop_waits_for_the_end_of_whole_work_and_cuts_what_comes_after_it() {
    let (whole, done) = (Whole::default(), RefCell::new(vec![]));
    let start = async {
        whole
            .run(async {
                moment().await;
                done.borrow_mut().push("whole");
                Ok::<_, String>(())
            })
            .await?;
        moment().await;
        done.borrow_mut().push("after");
        Ok(())
    };
    assert_eq!(stopped(start, &whole).await, Ok(None));
    assert_eq!(*done.borrow(), ["whole"]);
}

#[tokio::test]
async fn a_stop_cuts_other_work_at_once_and_a_start_that_ends_first_is_given() {
    let whole = Whole::default();
    assert_eq!(stopped(pending::<Result<(), _>>(), &whole).await, Ok(None));
    assert_eq!(stopped(ready(Ok(7)), &whole).await, Ok(Some(7)));
}

/// Work that takes a moment and fails.
async fn failing() -> Result<(), String> {
    moment().await;
    Err("no room".to_string())
}

#[tokio::test]
async fn an_error_of_whole_work_is_given_although_a_stop_was_asked() {
    let whole = Whole::default();
    // As in a real start: it still lets go of the setup lock before it gives the error.
    let failing = async {
        let failed: Result<(), _> = whole.run(failing()).await;
        moment().await;
        failed
    };
    assert_eq!(stopped(failing, &whole).await, Err("no room".into()));
    // A start that succeeds is not used: the person asked to stop.
    let whole = Whole::default();
    let work = async {
        moment().await;
        Ok::<_, String>(())
    };
    let ending = whole.run(work);
    assert_eq!(stopped(ending, &whole).await, Ok(None));
}
