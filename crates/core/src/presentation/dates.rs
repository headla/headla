//! What the three date controls (date, time, date and time) share: the options (the earliest and the
//! latest that may be chosen), how they are written, and the check of a written value against them.

use super::options::{normal_with, short};
use super::spec::{option, OptionKind, OptionSpec};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The longest field and value that fill in a date, in characters each.
pub const MAX_SET_WHEN_LEN: usize = 60;

/// What a date control holds: a day, a time of day, or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Day,
    Clock,
    Stamp,
}

/// A date, a time or a date and time: the earliest and the latest that may be chosen.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct DateOptions {
    pub min: Option<String>,
    pub max: Option<String>,
    /// "Fill in with the time when this field …" (issue #317): the field to watch, and the value it has to become.
    pub set_when_field: Option<String>,
    pub set_when_value: Option<String>,
    /// The minutes between the times the picker of a time offers (issue #250): a number that divides an hour, 5 when not set.
    pub step: Option<u32>,
}

/// The minutes between the times a picker offers when the field does not say.
pub const DEFAULT_STEP: u32 = 5;

/// The options the controls with a day describe the same way (issue #532): the field whose value fills in the time, and that
/// value.
pub const SET_WHEN_FIELD: OptionSpec = option(
    "set_when_field",
    "Fill in with the time when the field",
    OptionKind::Text,
)
.names_field(&["set_when_value"]);
/// See [`SET_WHEN_FIELD`].
pub const SET_WHEN_VALUE: OptionSpec = option("set_when_value", "becomes", OptionKind::Text);
/// The minutes between the times the picker of a control with a time offers.
pub const STEP: OptionSpec = option("step", "Minutes between the times offered", OptionKind::Int)
    .hint("15")
    .note("The time picker offers a time every this many minutes (5 when empty). A time can still be typed to the minute.");

/// A step of the picker is a number of minutes that divides an hour (1, 5, 15, 30, 60 …), and only a time has one.
fn check_step(shape: Shape, step: Option<u32>) -> Result<(), String> {
    match step {
        None => Ok(()),
        Some(_) if shape == Shape::Day => Err("A day has no time, so it has no step.".into()),
        Some(s) if s == 0 || 60 % s != 0 => {
            Err("step is a number of minutes that divides an hour: 1, 2, 3, 4, 5, 6, 10, 12, 15, 20, 30 or 60.".into())
        }
        Some(_) => Ok(()),
    }
}

impl Shape {
    fn written(self) -> &'static str {
        match self {
            Shape::Day => "YYYY-MM-DD",
            Shape::Clock => "HH:MM",
            Shape::Stamp => "YYYY-MM-DDTHH:MM",
        }
    }

    /// Is `s` written the way this shape is: `2026-01-31`, `09:30` or `2026-01-31T09:30`?
    fn fits(self, s: &str) -> bool {
        let digits = |p: &str, n: usize| p.len() == n && p.bytes().all(|b| b.is_ascii_digit());
        let day = |d: &str| {
            let mut p = d.split('-');
            let (y, m, dd) = (
                p.next().unwrap_or(""),
                p.next().unwrap_or(""),
                p.next().unwrap_or(""),
            );
            digits(y, 4)
                && digits(m, 2)
                && digits(dd, 2)
                && p.next().is_none()
                && (1..=12).contains(&m.parse::<u32>().unwrap_or(0))
                && (1..=31).contains(&dd.parse::<u32>().unwrap_or(0))
        };
        let time = |t: &str| {
            let mut p = t.split(':');
            let (h, m) = (p.next().unwrap_or(""), p.next().unwrap_or(""));
            digits(h, 2) && digits(m, 2) && p.next().is_none() && h < "24" && m < "60"
        };
        match self {
            Shape::Day => day(s),
            Shape::Clock => time(s),
            Shape::Stamp => s.split_once('T').is_some_and(|(d, t)| day(d) && time(t)),
        }
    }

    /// The part of a date value that is compared: the day, the time of day or both.
    fn stamp(self, s: &str) -> String {
        match self {
            Shape::Day => s.chars().take(10).collect(),
            Shape::Clock => s.chars().skip(11).take(5).collect(),
            Shape::Stamp => s.chars().take(16).collect(),
        }
    }
}

/// The options of a date control of this shape, checked, with defaults filled in.
pub fn normalize(shape: Shape, options: &Value) -> Result<Value, String> {
    let mut normal = normal_with::<DateOptions>(options, |o| {
        if shape == Shape::Clock && (o.set_when_field.is_some() || o.set_when_value.is_some()) {
            return Err("A time of day is not filled in when another field changes.".into());
        }
        for (label, v) in [("min", &o.min), ("max", &o.max)] {
            if v.as_deref().is_some_and(|s| !shape.fits(s)) {
                return Err(format!("{label} is written {}.", shape.written()));
            }
        }
        if matches!((&o.min, &o.max), (Some(lo), Some(hi)) if lo > hi) {
            return Err("min is later than max.".into());
        }
        let blank = |v: &Option<String>| v.as_deref().is_none_or(|s| s.trim().is_empty());
        if blank(&o.set_when_field) != blank(&o.set_when_value) {
            return Err(
                "set_when_field and set_when_value go together: give both or neither.".into(),
            );
        }
        for (label, v) in [
            ("set_when_field", &o.set_when_field),
            ("set_when_value", &o.set_when_value),
        ] {
            short(label, v.as_deref().unwrap_or_default(), MAX_SET_WHEN_LEN)?;
        }
        check_step(shape, o.step)
    })?;
    // The two options that fill a date in belong to a day and to a day with a time, not to a time of day.
    if let (Shape::Clock, Some(o)) = (shape, normal.as_object_mut()) {
        o.remove("set_when_field");
        o.remove("set_when_value");
    }
    // A day has no time to step through.
    if let (Shape::Day, Some(o)) = (shape, normal.as_object_mut()) {
        o.remove("step");
    }
    Ok(normal)
}

/// A written value stays between the earliest and the latest of the (normalised) options.
pub fn check_value(shape: Shape, v: &Value, opts: &Value) -> Result<(), String> {
    let at = shape.stamp(v.as_str().unwrap_or(""));
    if let Some(lo) = opts["min"].as_str().filter(|lo| at.as_str() < *lo) {
        return Err(format!("must not be before {lo}"));
    }
    if let Some(hi) = opts["max"].as_str().filter(|hi| at.as_str() > *hi) {
        return Err(format!("must not be after {hi}"));
    }
    Ok(())
}
