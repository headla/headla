//! The largest number of items one answer holds (issue #1490; OWASP ASVS 5.0.0 V15.2.2): an answer is built whole in memory, so no
//! request may ask for a list without an end. A list that is longer is never cut without a word: it is refused, and read page by page
//! or as an export. The server reads its own number from `HEADLA_MAX_LIMIT`.

use super::query::{Query, DEFAULT_LIMIT, MAX_LIMIT};
use crate::error::{ApiError, ApiResult};

/// How many times the items of a list an answer writes at most, the items shown in others included (issue #1565). An ordinary list of the
/// largest size shows an item or two in each of its own, so this number is larger than the one of a list.
const IN_ALL: i64 = 10;

/// The memory that the items shown in others take at most in one answer (issue #1632). The item counts alone leave room for ten thousand
/// copies of one long text. The items of the list itself are not in it: each of them is read once and copied into no other, and they have
/// [`ITEM_BYTES`]. The same on every server.
const SHOWN_BYTES: usize = 64_000_000;

/// The memory that the items of a list take at most in one answer, without those shown in them (issue #1687), and the entries of the
/// activity or the versions of an item (issue #1723). The same on every server.
const ITEM_BYTES: usize = 64_000_000;

/// The largest number of items one answer holds: [`MAX_LIMIT`] unless the server sets another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaxLimit {
    /// The items of the list, and those of the lists of linked items together.
    list: i64,
    /// Every item written into the answer, each time it is shown.
    in_all: i64,
}

/// The numbers of a server that sets none.
const DEFAULT: MaxLimit = MaxLimit {
    list: MAX_LIMIT,
    in_all: MAX_LIMIT * IN_ALL,
};

impl Default for MaxLimit {
    fn default() -> Self {
        DEFAULT
    }
}

impl MaxLimit {
    /// The answers of a server whose lists hold `list` items.
    fn of(list: i64) -> MaxLimit {
        MaxLimit {
            list,
            in_all: list.saturating_mul(IN_ALL),
        }
    }

    /// The numbers of one batch of an export, which is read again in smaller parts when it links too much: only the items in all count, so
    /// that one item with more linked items than a list holds is still exported (issue #1565).
    pub fn of_a_batch(self) -> MaxLimit {
        MaxLimit {
            list: self.in_all,
            ..self
        }
    }

    /// `HEADLA_MAX_LIMIT` as it is written: not set or empty is the default; anything but a whole number above 0 is an error that
    /// names the variable.
    pub fn from_text(text: Option<&str>) -> Result<MaxLimit, String> {
        let text = text.unwrap_or_default().trim();
        if text.is_empty() {
            return Ok(MaxLimit::default());
        }
        match text.parse::<i64>() {
            Ok(n) if n > 0 => Ok(MaxLimit::of(n)),
            _ => Err(format!(
                "HEADLA_MAX_LIMIT has to be a whole number of items above 0, not \"{text}\""
            )),
        }
    }

    /// The number itself, for a client that reads a longer list page by page.
    pub fn entries(self) -> u64 {
        self.list.unsigned_abs()
    }

    /// `limit`, or the largest number when that is smaller: the number of items of a page nobody gave a `limit` for.
    pub fn at_most(self, limit: i64) -> i64 {
        limit.min(self.list)
    }

    /// Refuse a `limit` above the largest number.
    pub(super) fn check(self, limit: i64) -> ApiResult<()> {
        match limit > self.list {
            true => Err(ApiError::invalid_query(self.too_many())),
            false => Ok(()),
        }
    }

    /// The rows to read for `limit`: as many as it says, and for -1 (as many as an answer holds) one more than the largest number, which
    /// tells [`MaxLimit::whole`] that there are too many without reading them all.
    pub fn rows(self, limit: i64) -> u64 {
        u64::try_from(limit).unwrap_or(self.list.saturating_add(1).unsigned_abs())
    }

    /// The rows read for `limit`, or a refusal when -1 asked for all of them and there are more than an answer holds.
    pub fn whole<T>(self, limit: i64, rows: Vec<T>) -> ApiResult<Vec<T>> {
        match limit < 0 && passes(rows.len(), self.list) {
            true => Err(ApiError::invalid_query(self.too_many())),
            false => Ok(rows),
        }
    }

    /// Refuse an answer whose lists of linked items hold `count` items together, when that is more than an answer holds. `field` is the
    /// one that passes the number.
    pub fn check_linked(self, field: &str, count: usize) -> ApiResult<()> {
        match passes(count, self.list) {
            true => Err(ApiError::TooManyItems(too_many_shown(
                field,
                "the lists of linked items hold",
                &items(self.list),
            ))),
            false => Ok(()),
        }
    }

    /// Refuse an answer of `count` items, those shown in other items included, when that is more than an answer writes. `field` is the one
    /// that passes the number.
    pub fn check_in_all(self, field: &str, count: usize) -> ApiResult<()> {
        match passes(count, self.in_all) {
            true => Err(ApiError::TooManyItems(too_many_shown(
                field,
                "the items and those shown in them are",
                &items(self.in_all),
            ))),
            false => Ok(()),
        }
    }

    /// Why a list is refused, and where the rest of it is read.
    fn too_many(self) -> String {
        format!(
            "\"limit\": an answer holds at most {} items. Read a longer list page by page with \"after\" (with \"page\" where a list has no \
             cursor), or a whole collection with the export (/export/{{collection}}).",
            self.list
        )
    }
}

/// Refuse an answer in which the items shown in others take `bytes` of memory together, when that is more than 64 MB. `field` is the one
/// that passes the number.
pub fn check_shown_bytes(field: &str, bytes: usize) -> ApiResult<()> {
    match bytes > SHOWN_BYTES {
        true => Err(ApiError::TooManyItems(too_many_shown(
            field,
            "the items shown in others take",
            "64 MB",
        ))),
        false => Ok(()),
    }
}

/// Refuse an answer whose own items take `bytes` of memory together, when that is more than 64 MB.
pub fn check_item_bytes(bytes: usize) -> ApiResult<()> {
    match bytes > ITEM_BYTES {
        true => Err(ApiError::TooManyItems(
            "\"limit\": the items take more than 64 MB of memory together, the most an answer holds. Ask for fewer items at once with \
             \"limit\" and read on with \"after\" (with \"page\" where a list has no cursor), name only the \"fields\" you need, or read \
             them with the export (/export/{collection})."
                .into(),
        )),
        false => Ok(()),
    }
}

/// Refuse an answer whose entries (of the activity, or the versions of an item) take `bytes` of memory together, when that is more than
/// 64 MB.
pub(super) fn check_entry_bytes(bytes: usize) -> ApiResult<()> {
    match bytes > ITEM_BYTES {
        true => Err(ApiError::TooManyItems(
            "\"limit\": the entries take more than 64 MB of memory together, the most an answer holds. Ask for fewer entries at once with \
             \"limit\" and read on with \"page\" or \"offset\"."
                .into(),
        )),
        false => Ok(()),
    }
}

/// A number of items, in words.
fn items(most: i64) -> String {
    format!("{most} items")
}

fn passes(count: usize, most: i64) -> bool {
    i64::try_from(count).unwrap_or(i64::MAX) > most
}

/// Why an answer is refused in which `what` more than `most` because of `field`, and where the rest of them is read.
fn too_many_shown(field: &str, what: &str, most: &str) -> String {
    format!(
        "\"fields\": with \"{field}\" {what} more than {most} together, the most an answer holds; an item counts each time it is \
         shown. Ask for fewer items with \"limit\", or read the linked items from their own collection, page by page with \"after\" or with \
         the export (/export/{{collection}})."
    )
}

impl Query {
    /// The part of `all` this query asks for with `limit`, `offset` and `page`, for a list the server has whole (the people, the roles).
    /// Without a `limit` it is all of them from `offset` on, as for a `limit` of -1. A `page` is refused then (issue #1633): every page
    /// would be the whole list, and a client that reads them until an empty one would never end.
    pub fn page_of<T>(&self, all: Vec<T>) -> ApiResult<Vec<T>> {
        if self.page.is_some() && (!self.limit_given || self.limit < 0) {
            return Err(ApiError::invalid_query(
                "\"page\" needs a \"limit\" here, the number of entries of a page (not -1).",
            ));
        }
        let (limit, skip) = match self.limit_given {
            true => (self.limit, self.effective_offset()?),
            false => (-1, i64::try_from(self.offset).unwrap_or(i64::MAX)),
        };
        let skip = usize::try_from(skip).unwrap_or(usize::MAX);
        let take = usize::try_from(self.max_limit.rows(limit)).unwrap_or(usize::MAX);
        let page = all.into_iter().skip(skip).take(take).collect();
        self.max_limit.whole(limit, page)
    }

    /// The query that only says in which order.
    pub fn sorted_by(sort: &[String]) -> Query {
        Query {
            sort: sort.to_vec(),
            ..Query::default()
        }
    }

    /// The query nobody has written a parameter of, on a server whose answers hold `max` items.
    pub(super) fn within(max: MaxLimit) -> Query {
        Query {
            limit: max.at_most(DEFAULT_LIMIT),
            max_limit: max,
            ..Query::default()
        }
    }
}

#[cfg(test)]
#[path = "max_limit_tests.rs"]
mod tests;
