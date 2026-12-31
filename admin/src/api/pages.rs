//! A list the admin needs whole (the people, the roles), read page by page (issue #1633): an answer holds at most `HEADLA_MAX_LIMIT`
//! entries, and the server refuses a longer list that is asked for at once. When it changes between two pages so
//! that an entry may be missing, it is read again (issue #1656): no entry is left out without a word.

use super::refused::Refused;
use super::typed::ask_refused;
use crate::app::state::AppState;
use crate::i18n::t;
use headla_wire::read::Field;
use std::collections::HashSet;

/// How many times a list is read before it is an error that it changes all the time.
const READS: usize = 5;

/// Every entry of the list at `path` (which may have a query, but no paging of its own), in its order; `id` tells one entry from another.
/// The pages are as long as an answer may be, so a list that fits into one answer is one request. When the server does not say how much an
/// answer holds, the list is asked for at once.
pub async fn every<T>(st: AppState, path: &str, id: fn(&T) -> &str) -> Result<Vec<T>, Refused>
where
    Vec<T>: Field,
{
    let Some(most) = st.most_entries().await else {
        return ask_refused(st, path).await;
    };
    for _ in 0..READS {
        if let Some(all) = unchanged(st, path, most, id).await? {
            return Ok(all);
        }
    }
    Err(Refused::plain(t!("api-pages-list-kept-changing")))
}

/// The list at `path` in pages of `most` entries, up to the first page that is not full. None when somebody may be missing because it
/// changed between two pages.
///
/// Nobody who is in the list when its last page is read is missing. That page tells how long the list is. Without an entry that comes twice,
/// at least as many were read, so one can be missing only when another one that was read is deleted by then. A deleted entry never comes
/// back: the pages before the last one, read once more, no longer have it. Entries that only change places in those pages are no reason to
/// read the list again: it keeps the order it was read in.
async fn unchanged<T>(
    st: AppState,
    path: &str,
    most: usize,
    id: fn(&T) -> &str,
) -> Result<Option<Vec<T>>, Refused>
where
    Vec<T>: Field,
{
    let (mut all, mut seen): (Vec<T>, _) = (vec![], HashSet::new());
    let before_last = loop {
        let part: Vec<T> = page(st, path, most, all.len()).await?;
        let (from, full) = (all.len(), part.len() >= most);
        for entry in part {
            if !seen.insert(id(&entry).to_string()) {
                return Ok(None);
            }
            all.push(entry);
        }
        if !full {
            break from;
        }
    };
    let mut still = HashSet::new();
    for from in (0..before_last).step_by(most) {
        let part: Vec<T> = page(st, path, most, from).await?;
        still.extend(part.iter().map(|e| id(e).to_string()));
    }
    let there = all.iter().take(before_last).all(|e| still.contains(id(e)));
    Ok(there.then_some(all))
}

/// The page of `most` entries of the list at `path` that begins after `from` of them.
pub(super) async fn page<T>(
    st: AppState,
    path: &str,
    most: usize,
    from: usize,
) -> Result<Vec<T>, Refused>
where
    Vec<T>: Field,
{
    let joint = if path.contains('?') { '&' } else { '?' };
    let asked = format!("{path}{joint}limit={most}&offset={from}");
    ask_refused(st, &asked).await
}

#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;
