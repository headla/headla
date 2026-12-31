//! Numbers as people type them: the decimal separator of the locale (`12,5` in German, `12.5` in
//! English), spaces and grouping marks, and a canonical form (`12.5`) for the value. A number is exact decimal text
//! (issue #253): what is typed is what is kept, `1,234.50` is `1234.50`, and a step is added to it without a float. Pure code,
//! unit-tested.

use headla_core::items::decimal::Decimal;

/// Languages that write a comma as the decimal separator. This is data about browser locales, not the list of the admin's own
/// languages: a browser in any of these languages gets a comma, whether or not the admin is translated into it.
const COMMA: [&str; 22] = [
    "de", "fr", "it", "es", "pt", "ru", "nl", "pl", "cs", "sk", "sv", "nb", "no", "da", "fi", "tr",
    "uk", "hu", "ro", "bg", "hr", "sl",
];

/// The decimal separator of a locale.
pub fn decimal_of(locale: &str) -> char {
    let lang = locale.split(['-', '_']).next().unwrap_or("").to_lowercase();
    if COMMA.contains(&lang.as_str()) {
        ','
    } else {
        '.'
    }
}

/// How many characters the box of a number is as wide as (issue #278): the longest of its limits as they are written, else ten; never fewer than
/// four or more than eighteen. A box sized to the range does not leave a wide empty space between the steppers and the value.
pub fn width_chars(min: Option<&str>, max: Option<&str>) -> usize {
    let longest = [min, max]
        .into_iter()
        .flatten()
        .map(|limit| limit.trim().chars().count())
        .max();
    longest.map_or(10, |n| (n + 4).clamp(4, 18))
}

/// The style of the box of a number: how many characters wide it is (`--chars`, which the stylesheet turns into a width with room for the
/// steppers).
pub fn box_style(min: Option<&str>, max: Option<&str>) -> String {
    format!("--chars:{}", width_chars(min, max))
}

/// The decimal separator of the browser's language.
pub fn browser_decimal() -> char {
    decimal_of(&crate::components::date_input::browser_locale())
}

/// The number (exact decimal text, `1234.50`) as the locale writes it: the locale's separator, every digit as it is.
pub fn format_number(v: &str, decimal: char) -> String {
    if decimal == '.' {
        v.to_string()
    } else {
        v.replace('.', &decimal.to_string())
    }
}

/// Read a typed number. Spaces (also no-break and thin ones) are dropped. The locale's separator
/// is the decimal mark. The other mark is a grouping mark when it stands before exactly three
/// digits and the locale's own mark is absent (`1.500` in German is 1500), else a decimal mark
/// (`1.5` in German is 1.5). Both marks together: the last one is the decimal mark.
pub fn parse_number(s: &str, decimal: char) -> Option<String> {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    let allowed = |c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+');
    if t.is_empty() || !t.chars().all(allowed) {
        return None;
    }
    let other = if decimal == '.' { ',' } else { '.' };
    let canonical = if t.contains(decimal) && t.contains(other) {
        let last = t.rfind(['.', ','])?;
        let (whole, frac) = (&t[..last], &t[last + 1..]);
        format!("{}.{}", whole.replace(['.', ','], ""), frac)
    } else if t.contains(decimal) {
        let (whole, frac) = t.split_once(decimal)?;
        format!("{whole}.{frac}")
    } else if t.contains(other) {
        let groups: Vec<&str> = t.split(other).collect();
        let grouped = groups.len() > 1 && groups[1..].iter().all(|g| g.len() == 3);
        if grouped && (decimal != '.' || groups.len() > 2 || groups[0].len() <= 3) {
            groups.concat()
        } else if groups.len() == 2 {
            format!("{}.{}", groups[0], groups[1])
        } else {
            return None;
        }
    } else {
        t
    };
    // As typed, digit for digit: 1,234.50 is 1234.50, never a float.
    Decimal::parse(&canonical).map(|d| d.text())
}

/// Exact decimal text as a float, for what is drawn and not kept (the place of a slider's thumb); None when it is not a number.
pub fn as_float(v: &str) -> Option<f64> {
    Decimal::parse(v)?.text().parse().ok()
}

/// Keep `v` inside `min` and `max` (a `v` that is not a number is left as it is).
pub fn clamp(v: &str, min: Option<&str>, max: Option<&str>) -> String {
    match Decimal::parse(v) {
        Some(d) => d
            .clamped(
                min.and_then(Decimal::parse).as_ref(),
                max.and_then(Decimal::parse).as_ref(),
            )
            .text(),
        None => v.to_string(),
    }
}

/// `v` moved by `steps` steps of `step`: the step is added to the value (exactly), the places of the longer of the two are kept, and
/// the result stays within the range. A `v` that is not a number starts from the minimum, or zero; a `step` that is not a number is one.
pub fn stepped(v: &str, steps: i32, step: &str, min: Option<&str>, max: Option<&str>) -> String {
    let start = Decimal::parse(v)
        .or_else(|| min.and_then(Decimal::parse))
        .or_else(|| Decimal::parse("0"));
    let step = Decimal::parse(step).or_else(|| Decimal::parse("1"));
    let (Some(start), Some(step)) = (start, step) else {
        return v.to_string();
    };
    let places = start.scale().max(step.scale());
    let mut moved = start.clone();
    for _ in 0..steps.unsigned_abs() {
        let next = if steps > 0 {
            moved.plus(&step)
        } else {
            moved.minus(&step)
        };
        match next {
            Some(n) => moved = n,
            None => return start.text(),
        }
    }
    clamp(&moved.with_scale(places).text(), min, max)
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
