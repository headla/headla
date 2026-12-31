//! `round(number, digits)`: a number rounded to a number of decimals (none by default).

use crate::items::expr::args::{as_number, number};
use super::{ExprFunction, Moment};
use serde_json::Value;

crate::registry_entry! {
    /// The `round` function.
    Round: "round", order 10
}

impl ExprFunction for Round {
    fn signature(&self) -> &'static str {
        "round(number, digits)"
    }

    fn about(&self) -> &'static str {
        "Rounds a number to the given number of decimals (0 when left out)."
    }

    fn call(&self, args: &[Value], _at: Moment) -> Result<Value, String> {
        let (x, digits) = match args {
            [x] => (as_number("round", x)?, 0.0),
            [x, d] => (as_number("round", x)?, as_number("round", d)?),
            _ => return Err("round takes a number and, if you like, the decimals to keep.".into()),
        };
        if !(0.0..=12.0).contains(&digits) || digits.fract() != 0.0 {
            return Err("round keeps a whole number of decimals from 0 to 12.".into());
        }
        let scale = 10f64.powi(digits as i32);
        number((x * scale).round() / scale)
    }
}
