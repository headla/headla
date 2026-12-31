//! Which numbers a number box takes (issue #270): inside the limits and, in a field of whole numbers or on a scale with steps, none
//! between two of them. One rule judges what is typed, says what is expected, moves a value by a step and tells a form that it may not
//! save. Numbers are exact decimal text. Pure code, unit-tested.

use super::parse::{browser_decimal, format_number, parse_number, stepped};
use crate::components::Check;
use crate::i18n::{isolate, t};
use headla_core::items::decimal::Decimal;

/// Which numbers between the limits are values.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Grid {
    /// All of them.
    #[default]
    Any,
    /// Whole numbers.
    Whole,
    /// The steps of this size from the lowest value on, and the highest value (the end of a scale, on a step or not).
    Steps(String),
}

/// The numbers a box takes, as exact decimal text.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct NumberRule {
    pub min: Option<String>,
    pub max: Option<String>,
    pub grid: Grid,
}

fn is_zero(v: &Decimal) -> bool {
    Decimal::parse("0").as_ref() == Some(v)
}

fn is_whole(v: &Decimal) -> bool {
    v.with_scale(0) == *v
}

/// The whole number at or just above (`up`) or below `v`.
fn whole_toward(v: &Decimal, up: bool) -> Decimal {
    let near = v.with_scale(0);
    let (Some(one), true) = (Decimal::parse("1"), (near < *v) == up && near != *v) else {
        return near;
    };
    let moved = if up {
        near.plus(&one)
    } else {
        near.minus(&one)
    };
    moved.unwrap_or(near)
}

/// The number with no zeros after its last place (`40.0` is `40`).
fn plain(v: &Decimal) -> String {
    let short = (0..v.scale())
        .map(|places| v.with_scale(places))
        .find(|w| w == v);
    short.unwrap_or_else(|| v.clone()).text()
}

impl NumberRule {
    /// The lowest value; in a field of whole numbers the first whole number inside the limit.
    fn lowest(&self) -> Option<Decimal> {
        let low = self.min.as_deref().and_then(Decimal::parse)?;
        Some(if self.grid == Grid::Whole {
            whole_toward(&low, true)
        } else {
            low
        })
    }

    /// The highest value; in a field of whole numbers the last whole number inside the limit.
    fn highest(&self) -> Option<Decimal> {
        let high = self.max.as_deref().and_then(Decimal::parse)?;
        Some(if self.grid == Grid::Whole {
            whole_toward(&high, false)
        } else {
            high
        })
    }

    /// The lowest and the highest value as text, the limits a key or a stepper moves to.
    /// Limits that hold no value (0.2 to 0.8 of whole numbers) are given as they are written.
    pub fn limits(&self) -> (Option<String>, Option<String>) {
        if self.holds_nothing() {
            return (self.min.clone(), self.max.clone());
        }
        (
            self.lowest().map(|v| plain(&v)),
            self.highest().map(|v| plain(&v)),
        )
    }

    /// Is the lowest value above the highest? Then no key or stepper has a value to go to.
    fn holds_nothing(&self) -> bool {
        matches!((self.lowest(), self.highest()), (Some(low), Some(high)) if low > high)
    }

    /// Where the steps start and how long they are; None when every number is a value.
    fn steps(&self) -> Option<(Decimal, Decimal)> {
        let zero = Decimal::parse("0")?;
        match &self.grid {
            Grid::Any => None,
            Grid::Whole => Some((zero, Decimal::parse("1")?)),
            Grid::Steps(by) => Some((self.lowest().unwrap_or(zero), Decimal::parse(by)?)),
        }
    }

    /// How far the number is from the step before it, seen from where the steps start; None when it is on a step.
    fn past(&self, v: &Decimal) -> Option<Decimal> {
        let (start, by) = self.steps()?;
        Some(v.minus(&start)?.left_over(&by)).filter(|left| !is_zero(left))
    }

    /// Is the text (exact decimal text) a number the box takes?
    pub fn takes(&self, text: &str) -> bool {
        let Some(v) = Decimal::parse(text) else {
            return false;
        };
        let (low, high) = (self.lowest(), self.highest());
        let end = matches!(self.grid, Grid::Steps(_)) && high.as_ref() == Some(&v);
        v.clamped(low.as_ref(), high.as_ref()) == v && (end || self.past(&v).is_none())
    }

    /// What typed text is: nothing, a number the box takes, another number, or no number.
    pub fn read(&self, text: &str, decimal: char) -> Check {
        if text.trim().is_empty() {
            return Check::Empty;
        }
        match parse_number(text, decimal) {
            Some(v) if !self.takes(&v) => Check::Outside(v),
            // A decimal keeps the places it was typed with; a whole number and a step have none to keep.
            Some(v) if self.grid == Grid::Any => Check::Valid(v),
            Some(v) => Check::Valid(Decimal::parse(&v).as_ref().map_or(v, plain)),
            None => Check::Invalid,
        }
    }

    /// What is wrong with the number a form holds for a field (exact decimal text, or the text that was typed when it is not a number):
    /// None when it is nothing or a number the box takes. The form then does not save, and says it.
    pub fn problem(&self, text: &str, label: &str) -> Option<String> {
        let sound = text.trim().is_empty() || self.takes(text);
        (!sound).then(|| {
            t!(
                "shared-typed-wrong",
                label = isolate(label),
                expected = self.expected()
            )
        })
    }

    /// Are the values whole numbers?
    fn is_whole(&self) -> bool {
        self.steps()
            .is_some_and(|(start, by)| is_whole(&start) && Decimal::parse("1") == Some(by))
    }

    /// What the message under a wrong number says: the kind of number, between the limits when there are both, else with an example and
    /// the limit there is. The numbers are written as the locale writes them.
    pub fn expected(&self) -> String {
        let written = |v: &str| format_number(v, browser_decimal());
        let (min, max) = self.limits();
        let (min, max) = (min.as_deref().map(written), max.as_deref().map(written));
        if let (Some(min), Some(max)) = (&min, &max) {
            return match &self.grid {
                _ if self.is_whole() => {
                    t!(
                        "components-number-input-expected-whole-between",
                        min = isolate(min),
                        max = isolate(max)
                    )
                }
                Grid::Steps(by) => t!(
                    "components-number-input-expected-steps",
                    min = isolate(min),
                    max = isolate(max),
                    step = isolate(&written(by))
                ),
                _ => t!(
                    "components-number-input-expected-between",
                    min = isolate(min),
                    max = isolate(max)
                ),
            };
        }
        let mut said = if self.is_whole() {
            t!("components-number-input-expected-whole")
        } else {
            t!(
                "components-number-input-expected",
                example = isolate(&written("12.5"))
            )
        };
        if let Some(min) = min {
            said.push(' ');
            said.push_str(&t!(
                "components-number-input-expected-min",
                min = isolate(&min)
            ));
        }
        if let Some(max) = max {
            said.push(' ');
            said.push_str(&t!(
                "components-number-input-expected-max",
                max = isolate(&max)
            ));
        }
        said
    }

    /// `v` moved by `n` steps of `step`, inside the limits. A number between two values goes to the next one first, so a step never
    /// lands on a number the box does not take; whole numbers move by whole steps.
    pub fn stepped(&self, v: &str, n: i32, step: &str) -> String {
        if self.holds_nothing() {
            return v.to_string();
        }
        let broken =
            self.grid == Grid::Whole && !Decimal::parse(step).is_some_and(|s| is_whole(&s));
        let step = if broken { "1" } else { step };
        let (min, max) = self.limits();
        let (min, max) = (min.as_deref(), max.as_deref());
        match self.next_value(v, n > 0) {
            Some(next) => stepped(&next, n - n.signum(), step, min, max),
            None => stepped(v, n, step, min, max),
        }
    }

    /// The value just above (`up`) or below a number that lies between two; None when it is on a step or is no number.
    fn next_value(&self, v: &str, up: bool) -> Option<String> {
        let v = Decimal::parse(v)?;
        let (past, (start, by)) = (self.past(&v)?, self.steps()?);
        let back = (v < start) == up;
        let gap = if back { past } else { by.minus(&past)? };
        let next = if up { v.plus(&gap) } else { v.minus(&gap) };
        next.map(|n| plain(&n))
    }

    /// The value a key sets, or None for a key that is not the field's.
    pub fn key_value(&self, v: &str, key: &str, step: &str) -> Option<String> {
        if self.holds_nothing() {
            return None;
        }
        let by = |n: i32| Some(self.stepped(v, n, step));
        let (min, max) = self.limits();
        match key {
            "ArrowUp" => by(1),
            "ArrowDown" => by(-1),
            "PageUp" => by(10),
            "PageDown" => by(-10),
            "Home" => min,
            "End" => max,
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "rule_tests.rs"]
mod tests;
