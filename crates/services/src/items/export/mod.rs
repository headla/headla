//! `GET /export/{collection}` (issue #525): every item the filter and the search find, in a file of a format of the
//! registry [`formats`], sent while it is read. The rows are read a batch at a time by cursor (`after`, the same read as a
//! list's, with every check of it, past the cache), and a batch is written and sent before the next one is read, so the
//! memory of an export does not grow with its size. The first batch is read before the answer starts, so a refusal (a
//! field the caller may not read, a filter that is wrong) is an ordinary error answer and not a broken file. A batch whose items link too
//! many others is read in smaller ones (issue #1565).

pub mod formats;
mod pace;
mod stream;
mod turns;

pub(super) use turns::Turns;

use super::{read::readable, ItemService, Listed};
use crate::shared::crud::CrudService;
use futures::stream::BoxStream;
use headla_access::Access;
use headla_core::items::told;
use headla_core::model::types::FilterClass;
use headla_core::*;
use headla_db::query::check_by_cursor;
use pace::Pace;
use serde_json::Value;
use tokio::sync::OwnedSemaphorePermit;
use tracing::Instrument;

/// Rows read in one batch, unless they link so many items that it is read in smaller ones.
pub const BATCH: i64 = 1000;

/// One column of an export: the field (`title`, or `author.name` for a field of a related item) and whether its cells are numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub path: String,
    pub numeric: bool,
}

/// An export on its way: what it is, the file name it suggests and its bytes, a batch at a time.
pub struct Export {
    pub media_type: &'static str,
    pub file_name: String,
    pub body: BoxStream<'static, Result<Vec<u8>, std::io::Error>>,
}

crate::opaque_debug!(Export);

/// The text of the value at `path` (`author.name` goes into the related item): a text as it is, a number or yes/no as
/// written, nothing for null or a missing field, JSON for a list or an object. A path through several related items
/// (`tags.name` of a many-to-many) is the values of every one of them, joined by a comma and a space.
pub fn cell(item: &Value, path: &str) -> String {
    let keys: Vec<&str> = path.split('.').collect();
    let mut found = vec![];
    reach(item, &keys, &mut found);
    let texts: Vec<String> = found
        .into_iter()
        .map(|value| match value {
            Value::Null => String::new(),
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })
        .filter(|t| !t.is_empty())
        .collect();
    texts.join(", ")
}

/// The values at `keys` under `value`, into every item of a list on the way.
fn reach<'a>(value: &'a Value, keys: &[&str], found: &mut Vec<&'a Value>) {
    match (keys.split_first(), value) {
        (None, _) => found.push(value),
        (Some(_), Value::Array(items)) => items.iter().for_each(|i| reach(i, keys, found)),
        (Some((key, rest)), _) => {
            if let Some(next) = value.get(*key) {
                reach(next, rest, found);
            }
        }
    }
}

/// The columns of `q.fields` (every field of `seen` with a column for `*`) that the caller may read (a field of `seen`, or a
/// path through one), each numeric when its own field is a number.
fn columns(seen: &Collection, q: &Query) -> Vec<Column> {
    let numeric = |path: &str| {
        seen.field(path)
            .is_some_and(|f| f.field_type.filter_class() == FilterClass::Number)
    };
    let mut out: Vec<Column> = vec![];
    for path in &q.fields {
        let paths: Vec<String> = match path.as_str() {
            "*" => seen
                .fields
                .iter()
                .filter(|f| f.has_column())
                .map(|f| f.field.clone())
                .collect(),
            one => {
                let first = one.split('.').next().unwrap_or(one);
                seen.field(first)
                    .map(|_| one.to_string())
                    .into_iter()
                    .collect()
            }
        };
        for p in paths {
            if !out.iter().any(|c| c.path == p) {
                out.push(Column {
                    numeric: numeric(&p),
                    path: p,
                });
            }
        }
    }
    out
}

/// The query of one batch: the caller's filter, search, sort and fields, by cursor from the start, no counts.
fn batch_query(q: &Query) -> ApiResult<Query> {
    if !q.aggregate.is_empty() {
        return Err(ApiError::invalid_query(
            "An export has rows; leave out \"aggregate\".",
        ));
    }
    // A wildcard into a related item would be one column of a literal `*`, empty in every row.
    if let Some(wild) = q.fields.iter().find(|f| *f != "*" && f.contains('*')) {
        return Err(ApiError::invalid_query(format!(
            "An export names each field of a related item, as \"author.name\"; \"{wild}\" is not a column.", wild = told(wild)
        )));
    }
    // The way to read more than an answer holds (issue #1490): what is limited is only what one batch keeps in memory (issue #1565).
    let max_limit = q.max_limit.of_a_batch();
    Ok(Query {
        after: Some(Cursor::Start),
        limit: max_limit.at_most(BATCH),
        max_limit,
        page: None,
        offset: 0,
        count: vec![],
        ..q.clone()
    })
}

/// The columns of the export `q` asks for, when the caller may have it: the right to the collection and to every column it names, and a
/// filter and an order the database can use.
fn checked_columns(a: &Access, coll: &str, q: &Query, caller: &Caller) -> ApiResult<Vec<Column>> {
    let (_, seen) = readable(a, coll, q, caller)?;
    check_by_cursor(&a.snap, &seen, q)?;
    let columns = columns(&seen, q);
    if columns.is_empty() {
        return Err(ApiError::forbidden());
    }
    Ok(columns)
}

impl ItemService {
    /// Export the items of `coll` that `q` finds, as the caller may read them, in `format`.
    pub async fn export(
        &self,
        coll: &str,
        q: &Query,
        caller: &Caller,
        format: &str,
    ) -> ApiResult<Export> {
        let kind = formats::shared().get(format).ok_or_else(|| {
            let known: Vec<&str> = formats::shared().ids().collect();
            ApiError::invalid_query(format!("\"format\" is one of: {}.", known.join(", ")))
        })?;
        let q = batch_query(q)?;
        // Refused before it waits for a turn (issue #1680); each batch is checked again when it is read.
        let columns = checked_columns(&*self.access().await?, coll, &q, caller)?;
        let turn = self.exports.first(caller).await?;
        let pace = Pace::up_to(q.limit);
        let first = self.read_batch(coll, (&q, pace), caller, turn).await?;
        let body = stream::batches(
            self.clone(),
            (coll, q, caller.clone()),
            (kind, columns),
            first,
        );
        Ok(Export {
            media_type: kind.media_type(),
            file_name: format!("{coll}.{}", kind.extension()),
            body,
        })
    }

    /// One batch of at most as many rows as `pace` says, in its `turn`, and the pace of the next one. It is the read of a list past the cache,
    /// which may take longer than another query of a request (issue #1491), because an export is meant to read a whole collection. A batch
    /// whose items link more than one holds is read again with half of the rows, in the same turn, down to one; only an item that alone links
    /// more is refused. The batches grow again after several that fitted ([`Pace`]), so one such item does not slow down the rest of the export.
    ///
    /// The read holds the turn, not the request: PostgreSQL goes on with the query of a client that went away, and the connection is taken
    /// until it ends.
    async fn read_batch(
        &self,
        coll: &str,
        (q, mut pace): (&Query, Pace),
        caller: &Caller,
        turn: OwnedSemaphorePermit,
    ) -> ApiResult<(Listed, Pace)> {
        let whose = match caller.kind() {
            CallerKind::Anonymous => headla_db::Whose::Visitor,
            _ => headla_db::Whose::Person,
        };
        let (items, coll, q, caller) = (self.clone(), coll.to_string(), q.clone(), caller.clone());
        let read = async move {
            let _turn = turn;
            loop {
                let part = Query {
                    limit: pace.rows(),
                    ..q.clone()
                };
                let read = items.read_list(&coll, &part, &caller, false);
                let read = headla_db::for_caller(whose, headla_db::in_long_read(read)).await;
                match (&read, pace.refused()) {
                    (Err(ApiError::TooManyItems(_)), Some(smaller)) => pace = smaller,
                    _ => return Ok((read?, pace.fitted())),
                }
            }
        };
        tokio::spawn(read.in_current_span())
            .await
            .map_err(|e| ApiError::internal(e.to_string()))?
    }
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
