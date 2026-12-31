//! Some entries of a list whose entries may be long (the activity, the versions of an item). An answer holds a limited amount of memory, so
//! the server refuses entries with long texts that are asked for together (issue #1723). They are then read in smaller parts, and the page
//! that asked gets the same entries as from one answer.

use super::pages::page;
use crate::app::state::AppState;
use headla_wire::read::Field;
use std::collections::HashSet;

/// The code of the refusal of a list that is too much for one answer. A query that is wrong for another reason has it too: it is refused
/// again for a single entry, and that refusal is the error.
const TOO_MUCH: &str = "INVALID_QUERY_PARAMETER";

/// The `limit` entries after the first `offset` of the list at `path` (which may have a query, but no paging of its own), fewer when the
/// list ends before; `id` tells one entry from another. An entry that comes twice, because a new one was added between two parts, is kept
/// once.
pub async fn in_parts<T>(
    st: AppState,
    path: &str,
    limit: usize,
    offset: usize,
    id: fn(&T) -> i64,
) -> Result<Vec<T>, String>
where
    Vec<T>: Field,
{
    let (mut found, mut seen): (Vec<T>, _) = (vec![], HashSet::new());
    let (mut at_once, mut from) = (limit, offset);
    while found.len() < limit {
        let most = at_once.min(limit - found.len());
        match page::<T>(st, path, most, from).await {
            Ok(part) => {
                let read = part.len();
                from += read;
                found.extend(part.into_iter().filter(|entry| seen.insert(id(entry))));
                if read < most {
                    break;
                }
            }
            Err(refused) if most > 1 && refused.code == TOO_MUCH => at_once = most / 2,
            Err(refused) => return Err(refused.message),
        }
    }
    Ok(found)
}

#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;
