//! `now`: the moment the request runs in, or the one `offset` minutes, hours or days away: `{"_fn": "now", "offset": "-7d"}` is seven
//! days before now (issue #1136).

use crate::items::filter::offset;
pub use offset::{Offset, Unit};
use serde_json::{Map, Value};

crate::registry_entry! {
    /// The variable.
    Now: "now", order 40
}

impl super::VariableSpec for Now {
    fn label(&self) -> &'static str {
        "now"
    }

    fn example(&self) -> &'static str {
        r#"{"seen": {"_gte": {"_fn": "now", "offset": "-7d"}}}"#
    }

    fn moves_with_time(&self) -> bool {
        true
    }

    fn accepts(&self, options: &Map<String, Value>) -> bool {
        offset::at_most_an_offset(options, |_| true)
    }

    fn takes(&self) -> String {
        format!(
            "\"{}\" in minutes, hours or days, such as \"30m\", \"+2h\" or \"-7d\", and no other key",
            offset::KEY
        )
    }
}

/// How far `call` moves the variable; None when it names no offset.
pub fn offset_of(call: &Value) -> Option<Offset> {
    offset::offset_of(call)
}
