//! `lower(text)`: text in small letters.

use crate::items::expr::args::{as_text, exactly};
use crate::items::expr::text_limit;
use super::{ExprFunction, Moment};
use serde_json::Value;

crate::registry_entry! {
    /// The `lower` function.
    Lower: "lower", order 70
}

impl ExprFunction for Lower {
    fn signature(&self) -> &'static str {
        "lower(text)"
    }

    fn about(&self) -> &'static str {
        "The text in small letters."
    }

    fn call(&self, args: &[Value], _at: Moment) -> Result<Value, String> {
        let text = as_text("lower", &exactly("lower", args, 1)?[0])?;
        // Some letters take more bytes in the other case, so the letters of the answer count.
        text_limit::step(text.chars().flat_map(char::to_lowercase).map(char::len_utf8))?;
        Ok(Value::String(text.to_lowercase()))
    }
}
