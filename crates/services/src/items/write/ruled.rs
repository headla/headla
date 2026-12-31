//! Calculated fields and form rules on a write (issue #95): the payload a client sent becomes the payload that is written. The
//! server is the authority: a calculated field gets its value whatever the client sent, and the rules that refuse are enforced
//! here because the admin can be bypassed through the API. A new item on its own is worked out at once. A write of a batch is worked
//! out when it runs (`Recalc`): an update from the stored item, under a lock on the row, so two writes at the same time cannot each
//! read old values; a new item with the keys that earlier writes of the batch made.
//! The stored item is read with all its columns: what a caller may see is picked later, so a field hidden from the caller still
//! counts in a formula or a rule.

use super::super::row::{insert_row, update_row};
use super::super::ItemService;
use headla_access::Filled;
use headla_core::items::rules::{on_write, on_write_with_links};
use headla_core::*;
use serde_json::{Map, Value};

/// Has the collection a formula or a rule?
pub(super) fn is_ruled(c: &Collection) -> bool {
    c.fields
        .iter()
        .any(|f| f.formula.is_some() || !f.rules.is_empty())
}

/// The columns of a write of an item of `c` with the values `obj`: every column of a new item, or the changed ones of an update.
pub(super) fn columns_of(c: &Collection, new: bool, obj: &Map<String, Value>) -> ApiResult<Row> {
    if new {
        insert_row(c, obj)
    } else {
        update_row(c, obj)
    }
}

/// The row of a write of an item of `c`, worked out when the write runs (see [`Recalc`]): `stored` is the item as it is then (None for a
/// new one), `filled` the write with its presets, and `now` the time in seconds since 1970. The keys the write holds by then (`held`)
/// take the place of their stand-ins, so formulas and rules read the real ones. `kept` are the fields whose links stay as they are
/// (`kept_links`).
fn ruled_row(
    c: &Collection,
    (stored, held): (Option<&Item>, &Row),
    (filled, kept): (&Filled, &[String]),
    now: i64,
) -> ApiResult<Row> {
    let mut obj = filled.values.clone();
    for (f, v) in held {
        if let ColumnValue::Value(key) = v {
            obj.insert(f.field.clone(), Value::clone(key));
        }
    }
    let written = on_write_with_links(c, (stored, kept), &obj, now)?;
    Ok(filled.columns(columns_of(c, stored.is_none(), &written)?))
}

/// [`ruled_row`] for later: worked out when the write runs. `sent` are the values taken out of `filled`: a planned write only points at
/// its values (issue #1606), and copies them back into `filled` when its turn comes.
pub(super) fn ruled_later(
    c: &Collection,
    sent: SharedValues,
    (filled, kept): (Filled, Vec<String>),
    now: i64,
) -> Recalc {
    let (c, values) = (c.clone(), sent.clone());
    let row = move |stored: Option<&Item>, held: &Row| {
        let mut filled = filled.clone();
        filled.values = values.to_map();
        ruled_row(&c, (stored, held), (&filled, &kept), now)
    };
    Recalc::new(sent, row)
}

impl ItemService {
    /// Seconds since 1970 now, for `now()` in a formula and the preset `now`.
    pub(super) fn seconds(&self) -> i64 {
        i64::try_from((self.ctx.clock)()).unwrap_or(0)
    }

    /// The payload to write for a new item of `c`: the client's `obj` with the values of calculated fields and `set` rules, after
    /// the refusing rules passed. A collection with no formula and no rule is passed through.
    pub(super) fn ruled_new(
        &self,
        c: &Collection,
        obj: &Map<String, Value>,
    ) -> ApiResult<Map<String, Value>> {
        if !is_ruled(c) {
            return Ok(obj.clone());
        }
        on_write(c, None, obj, self.seconds())
    }
}
