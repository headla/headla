//! `upper(text)`: text in capital letters.

use crate::items::expr::args::{as_text, exactly};
use crate::items::expr::text_limit;
use super::{ExprFunction, Moment};
use serde_json::Value;

crate::registry_entry! {
    /// The `upper` function.
    Upper: "upper", order 80
}

impl ExprFunction for Upper {
    fn signature(&self) -> &'static str {
        "upper(text)"
    }

    fn about(&self) -> &'static str {
        "The text in capital letters."
    }

    fn call(&self, args: &[Value], _at: Moment) -> Result<Value, String> {
        let text = as_text("upper", &exactly("upper", args, 1)?[0])?;
        // Some letters take more bytes in the other case, so the letters of the answer count.
        text_limit::step(text.chars().flat_map(char::to_uppercase).map(char::len_utf8))?;
        Ok(Value::String(text.to_uppercase()))
    }
}
