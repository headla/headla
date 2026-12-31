//! The offset a variable about a moment may carry (`"-7d"`): a sign or none, 1 to 5 digits and one unit. What is read is a number and
//! a unit, so no text of a rule or filter reaches the SQL.

use serde_json::{Map, Value};

/// The key of a variable object that holds the offset.
pub(super) const KEY: &str = "offset";

/// What an offset counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// `m`
    Minutes,
    /// `h`
    Hours,
    /// `d`
    Days,
}

/// A length of time, before (negative) or after the moment the variable stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offset {
    /// How many units, from -99999 to 99999.
    pub amount: i32,
    /// What it counts.
    pub unit: Unit,
}

/// The offset that `call`, a whole variable object, names; None when it names none that can be read.
pub(super) fn offset_of(call: &Value) -> Option<Offset> {
    call.get(KEY).and_then(read)
}

/// Are `options`, the keys of a variable object beside `_fn`, empty or one offset that `takes` allows?
pub(super) fn at_most_an_offset(
    options: &Map<String, Value>,
    takes: impl Fn(Offset) -> bool,
) -> bool {
    let moved = options.get(KEY).and_then(read).is_some_and(takes);
    options.len() == usize::from(moved)
}

fn read(offset: &Value) -> Option<Offset> {
    let text = offset.as_str()?;
    let (signed, unit) = [('m', Unit::Minutes), ('h', Unit::Hours), ('d', Unit::Days)]
        .into_iter()
        .find_map(|(letter, unit)| Some((text.strip_suffix(letter)?, unit)))?;
    let (sign, digits) = match signed.strip_prefix('-') {
        Some(digits) => (-1, digits),
        None => (1, signed.strip_prefix('+').unwrap_or(signed)),
    };
    let plain = (1..=5).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    let amount: i32 = plain.then(|| digits.parse().ok()).flatten()?;
    Some(Offset {
        amount: sign * amount,
        unit,
    })
}
