//! What every request has a limit of: the time of its database queries (issue #1491) and its wait for the turns of its passwords
//! (issue #1607); and whose connections it takes (issues #1861 and #1924).

use crate::auth::passwords::{LONGEST_WAIT, WAIT_LEFT};
use std::cell::Cell;
use std::future::Future;

pub use headla_db::{caller_is, Whose};

/// [`in_request`] on the connections of `whose`, until [`caller_is`] says something else.
pub async fn in_request_of<F: Future>(whose: Whose, work: F) -> F::Output {
    headla_db::for_caller(whose, in_request(work)).await
}

/// Run `work` as one request: its database queries have the time limit, and all its password hashes and checks together wait at
/// most [`LONGEST_WAIT`] for their turns. A task it starts (`tokio::spawn`) does not belong to it.
pub async fn in_request<F: Future>(work: F) -> F::Output {
    let work = headla_db::in_request(work);
    WAIT_LEFT.scope(Cell::new(LONGEST_WAIT), work).await
}
