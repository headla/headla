//! `today`: the first moment of today in the project's default time zone (UTC when it has none), or of the day `offset` whole days
//! away: `{"_fn": "today", "offset": "-1d"}` is the start of yesterday (issue #1137).

use crate::items::filter::offset::{self, Offset, Unit};
use serde_json::{Map, Value};

crate::registry_entry! {
    /// The variable.
    Today: "today", order 50
}

impl super::VariableSpec for Today {
    fn label(&self) -> &'static str {
        "the start of today"
    }

    fn example(&self) -> &'static str {
        r#"{"seen": {"_gte": {"_fn": "today"}}}"#
    }

    fn moves_with_time(&self) -> bool {
        true
    }

    fn accepts(&self, options: &Map<String, Value>) -> bool {
        offset::at_most_an_offset(options, |offset| days(offset).is_some())
    }

    fn takes(&self) -> String {
        format!("\"{}\" in whole days, such as \"-1d\", and no other key", offset::KEY)
    }
}

/// The days `call` moves the variable by; None when it names no offset.
pub fn offset_days(call: &Value) -> Option<i32> {
    offset::offset_of(call).and_then(days)
}

/// The days of an offset; None for any other unit: a start of a day moves by whole days only.
fn days(offset: Offset) -> Option<i32> {
    (offset.unit == Unit::Days).then_some(offset.amount)
}
