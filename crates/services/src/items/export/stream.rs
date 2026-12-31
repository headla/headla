//! The bytes of an export, a batch at a time: the head with the first batch (already read), then each next batch, read only
//! when the answer asks for more bytes (the body pulls the stream), then the foot. At most one batch is in memory.

use super::formats::ExportFormat;
use super::pace::Pace;
use super::{Column, ItemService};
use crate::items::Listed;
use futures::stream::{self, BoxStream, StreamExt};
use headla_core::{ApiResult, Caller, Cursor, Query};
use serde_json::Value;

/// Where the export is: a batch read and not yet written, a cursor to read the next one from, or the end. With the pace of the next one.
enum At {
    Read(Listed, Pace, bool),
    After(Cursor, Pace),
    Done,
}

/// What every step needs.
struct Run {
    items: ItemService,
    coll: String,
    q: Query,
    caller: Caller,
    kind: &'static dyn ExportFormat,
    columns: Vec<Column>,
}

impl Run {
    /// The text of a batch read, and where the export goes on from (the foot after the last batch).
    fn write(&self, (listed, pace): (Listed, Pace), first: bool) -> (String, At) {
        let mut text = if first {
            self.kind.head(&self.columns)
        } else {
            String::new()
        };
        // A list is its rows; a singleton is read as its one item (or null before it has one).
        let rows = match &listed.data {
            Value::Array(rows) => rows.as_slice(),
            Value::Null => &[],
            one => std::slice::from_ref(one),
        };
        text.push_str(&self.kind.rows(&self.columns, rows));
        let next = match listed.next {
            Some(cursor) => At::After(cursor, pace),
            None => {
                text.push_str(&self.kind.foot());
                At::Done
            }
        };
        (text, next)
    }

    /// The batch after `cursor`, which is never written as text: it holds the sort values however long they are, so the export goes
    /// on even when the row it stopped at has been deleted meanwhile (issue #1010).
    async fn read_after(&self, cursor: Cursor, pace: Pace) -> ApiResult<(Listed, Pace)> {
        let q = Query {
            after: Some(cursor),
            ..self.q.clone()
        };
        let turn = self.items.exports.next(&self.caller).await?;
        let read = self
            .items
            .read_batch(&self.coll, (&q, pace), &self.caller, turn);
        read.await
    }

    /// One step: the bytes of the next batch, or the end.
    async fn step(self, at: At) -> Option<(Result<Vec<u8>, std::io::Error>, (Run, At))> {
        let (batch, first) = match at {
            At::Done => return None,
            At::Read(listed, pace, first) => ((listed, pace), first),
            At::After(cursor, pace) => match self.read_after(cursor, pace).await {
                Ok(batch) => (batch, false),
                Err(e) => {
                    tracing::error!(error = %e, collection = %self.coll, "an export stopped before its end");
                    let failed = std::io::Error::other("the export could not be read to its end");
                    return Some((Err(failed), (self, At::Done)));
                }
            },
        };
        let (text, at) = self.write(batch, first);
        Some((Ok(text.into_bytes()), (self, at)))
    }
}

/// The stream of an export whose first batch is `first`, read with the pace of the next one.
pub(super) fn batches(
    items: ItemService,
    (coll, q, caller): (&str, Query, Caller),
    (kind, columns): (&'static dyn ExportFormat, Vec<Column>),
    (first, pace): (Listed, Pace),
) -> BoxStream<'static, Result<Vec<u8>, std::io::Error>> {
    let run = Run {
        items,
        coll: coll.to_string(),
        q,
        caller,
        kind,
        columns,
    };
    stream::unfold((run, At::Read(first, pace, true)), |(run, at)| run.step(at)).boxed()
}
