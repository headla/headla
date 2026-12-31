//! What the axe sweeps found, page by page, and the time each page gets (issue #1329). The limit is for one page, not for the whole list:
//! a server that runs several self-tests needs more time for the list, and a page that hangs is named instead of the step alone.

use crate::axe::Violation;
use std::future::Future;
use std::time::Duration;

/// The longest one page may take: open it, let it settle and run axe on it. It takes 2 to 5 seconds as a rule.
pub(crate) const PAGE_LIMIT: Duration = Duration::from_secs(60);

/// Do `work` on the page `place` within `limit`; the outer error names a page that did not finish, which ends the sweep.
pub(crate) async fn in_time<T>(
    place: &str,
    limit: Duration,
    work: impl Future<Output = T>,
) -> Result<T, String> {
    tokio::time::timeout(limit, work)
        .await
        .map_err(|_| format!("{place} did not finish in {} s", limit.as_secs().max(1)))
}

/// Look at the page `place` within [`PAGE_LIMIT`] and note what axe found there.
pub(crate) async fn look_at(
    found: &mut Vec<String>,
    place: &str,
    look: impl Future<Output = Result<Vec<Violation>, String>>,
) -> Result<(), String> {
    let seen = in_time(place, PAGE_LIMIT, look).await?;
    note(found, place, seen);
    Ok(())
}

/// Note the violations of a page, or why it could not be looked at, named by the page.
pub(crate) fn note(found: &mut Vec<String>, place: &str, seen: Result<Vec<Violation>, String>) {
    match seen {
        Ok(list) => found.extend(list.iter().map(|v| format!("{place}: {}", v.describe()))),
        Err(e) => found.push(format!("{place}: {e}")),
    }
}

/// The end of a sweep that a page stopped: that page, and what was found before it.
pub(crate) fn stopped(why: String, found: &[String]) -> String {
    if found.is_empty() {
        why
    } else {
        format!("{why}; found before it: {}", found.join(" | "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `wait::tests::the_clean_up_runs_when_the_limit_drops_the_work_and_sees_what_the_work_made` (the limit of a
    // whole step); it cannot be extended, because its error names no page, and that name is the point here.
    #[tokio::test]
    async fn a_page_that_hangs_is_named_and_one_in_time_gives_its_answer() {
        let limit = Duration::from_millis(50);
        let hung = in_time("/admin/jobs", limit, std::future::pending::<()>()).await;
        assert_eq!(
            hung,
            Err("/admin/jobs did not finish in 1 s".to_string())
        );
        assert_eq!(in_time("/admin/jobs", limit, async { 7 }).await, Ok(7));
    }

    #[tokio::test]
    async fn what_was_found_before_a_page_that_hangs_is_kept() {
        let mut found = vec![];
        let failed = look_at(&mut found, "/admin/users", async { Err("no page".into()) }).await;
        assert_eq!(failed, Ok(()), "a page with a fault does not end the sweep");
        let end = stopped("/admin/jobs did not finish in 60 s".into(), &found);
        assert_eq!(
            end,
            "/admin/jobs did not finish in 60 s; found before it: /admin/users: no page"
        );
        assert_eq!(stopped("late".into(), &[]), "late");
    }
}
