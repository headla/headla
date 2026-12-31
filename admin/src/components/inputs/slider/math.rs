//! The arithmetic of sliders: where a value sits on the track, which value a position, a key or a
//! typed number gives (the first two snapped to the step, inside the range), where a dragged thumb is drawn (under
//! the pointer, between the steps), which thumb a click moves, and how two thumbs keep their order.
//! Pure code, unit-tested.

use crate::components::inputs::number_input::{as_float, Grid, NumberRule};

/// Where `v` sits on the track, from 0 to 1.
pub fn fraction(v: f64, min: f64, max: f64) -> f64 {
    if max <= min {
        0.0
    } else {
        ((v - min) / (max - min)).clamp(0.0, 1.0)
    }
}

/// The value at `f` (0 to 1) along the track, on the grid of `step` that starts at `min`.
pub fn value_at(f: f64, min: f64, max: f64, step: f64) -> f64 {
    let raw = min + f.clamp(0.0, 1.0) * (max - min);
    snap(raw, min, max, step)
}

/// `v` on the step grid and inside the range.
pub fn snap(v: f64, min: f64, max: f64, step: f64) -> f64 {
    let (min, step) = (nine(min), nine(step));
    let snapped = if step > 0.0 {
        let n = ((v - min) / step).round();
        let at = nine(min + n * step);
        // The rounded step can leave the last step a hair short of the end: that is the end.
        // Its size is the rounding error of the grid (each step and the end are kept to 9 places), far below half a step.
        let slack = ((n.abs() + 1.0) * 0.5e-9).min(step / 4.0);
        if (max - at).abs() <= slack {
            max
        } else {
            at
        }
    } else {
        v
    };
    inside(snapped, min, max)
}

/// `v` to 9 decimal places: the grid of a slider, for `snap` and for `slider_rule` alike, so that a value is a step of the rule that
/// judges it (a step of a third is 0.333333333).
pub fn nine(v: f64) -> f64 {
    (v * 1e9).round() / 1e9
}

/// The step as the number box and the rule read it (the rule's own grid).
pub fn step_text(step: f64) -> String {
    as_text(nine(step))
}

/// `v` kept between `lo` and `hi` (never a panic when the two are the wrong way round).
fn inside(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

/// A dragged thumb: where it is drawn (the fraction of the track under the pointer, kept inside
/// the range and behind the thumb next to it) and the values it gives (snapped to the step). The
/// thumb moves smoothly while the value jumps from step to step (issue #247).
pub fn follow(
    values: &[f64],
    which: usize,
    f: f64,
    min: f64,
    max: f64,
    step: f64,
) -> (f64, Vec<f64>) {
    let raw = min + f.clamp(0.0, 1.0) * (max - min);
    let lo = which
        .checked_sub(1)
        .and_then(|i| values.get(i))
        .copied()
        .unwrap_or(min);
    let hi = values.get(which + 1).copied().unwrap_or(max);
    let next = moved(values, which, snap(raw, min, max, step));
    (fraction(inside(raw, lo, hi), min, max), next)
}

/// The numbers the box beside the track takes: the values the thumb can have.
pub fn slider_rule(min: f64, max: f64, step: f64) -> NumberRule {
    NumberRule {
        min: Some(as_text(nine(min))),
        max: Some(as_text(max)),
        grid: Grid::Steps(step_text(step)),
    }
}

/// The value of a number typed into the box beside the track; none for text that is not a number, a number outside the range and one
/// between two steps (it is wrong, never moved to a value). `text` is exact decimal text, as the number box passes it on in every locale.
pub fn from_text(text: &str, rule: &NumberRule) -> Option<f64> {
    as_float(text).filter(|_| rule.takes(text))
}

/// A value as the number box writes it (`40`, `0.3`).
pub fn as_text(v: f64) -> String {
    format!("{v}")
}

/// The key a slider reads for `key`: in a right-to-left language the thumbs run from the right, so Left and Right trade places
/// (WAI-ARIA: the arrow toward the larger value moves a thumb toward the end of the track).
pub fn arrow_key(key: &str, rtl: bool) -> &str {
    match (rtl, key) {
        (true, "ArrowLeft") => "ArrowRight",
        (true, "ArrowRight") => "ArrowLeft",
        _ => key,
    }
}

/// The value a key sets (WAI-ARIA Authoring Practices "Slider"): Right and Up one step more, Left
/// and Down one less, Home and End the ends, Page Up and Page Down ten steps.
pub fn key_value(v: f64, key: &str, min: f64, max: f64, step: f64) -> Option<f64> {
    let by = |n: f64| snap(v + n * step, min, max, step);
    Some(match key {
        "ArrowRight" | "ArrowUp" => by(1.0),
        "ArrowLeft" | "ArrowDown" => by(-1.0),
        "PageUp" => by(10.0),
        "PageDown" => by(-10.0),
        "Home" => nine(min),
        "End" => max,
        _ => return None,
    })
}

/// The thumb a click at value `v` moves: the nearest (the lower one on a tie, unless both sit at
/// the top and the click is above them).
pub fn nearest(values: &[f64], v: f64) -> usize {
    let mut best = 0;
    for (i, x) in values.iter().enumerate() {
        let better = (x - v).abs() < (values[best] - v).abs()
            || ((x - v).abs() == (values[best] - v).abs() && v > *x);
        if better {
            best = i;
        }
    }
    best
}

/// `values` with thumb `which` moved to `v`, never past the thumb next to it.
pub fn moved(values: &[f64], which: usize, v: f64) -> Vec<f64> {
    let mut next = values.to_vec();
    let lo = if which > 0 {
        values[which - 1]
    } else {
        f64::MIN
    };
    let hi = values.get(which + 1).copied().unwrap_or(f64::MAX);
    if let Some(slot) = next.get_mut(which) {
        *slot = inside(v, lo, hi);
    }
    next
}

#[cfg(test)]
#[path = "math_tests.rs"]
mod tests;
