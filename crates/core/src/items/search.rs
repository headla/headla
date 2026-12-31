//! What the search box of a list means (issue #105), as plain data the server and the admin share: the input is cut into terms (a quoted phrase stays
//! together), each term is read for what it could be (a UUID, a number, a day, yes or no), and the text of a result can be cut into the parts that
//! match and the parts that do not, so the admin marks exactly what the server found. No database here.

use crate::items::decimal::Decimal;
use crate::time::{Date, DateOrder};

/// The most terms of a search (the rest of the input is not looked at).
pub const MOST_TERMS: usize = 8;
/// The most characters of a term.
pub const MOST_CHARS: usize = 100;

/// The terms of a search input: words separated by white space, a phrase in double quotes as one term. An unclosed quote takes the rest of the input.
/// Empty terms are dropped, a term is cut at [`MOST_CHARS`] characters and at most [`MOST_TERMS`] are kept.
pub fn terms(input: &str) -> Vec<String> {
    let (mut out, mut current, mut quoted) = (Vec::new(), String::new(), false);
    let flush = |current: &mut String, out: &mut Vec<String>| {
        let term: String = current.trim().chars().take(MOST_CHARS).collect();
        if !term.is_empty() {
            out.push(term);
        }
        current.clear();
    };
    for c in input.chars() {
        match (c, quoted) {
            ('"', _) => {
                flush(&mut current, &mut out);
                quoted = !quoted;
            }
            (c, false) if c.is_whitespace() => flush(&mut current, &mut out),
            (c, _) => current.push(c),
        }
    }
    flush(&mut current, &mut out);
    out.truncate(MOST_TERMS);
    out
}

/// What a term could be besides text (a term can be several things at once: `2026` is a number, and also text).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shape {
    /// The term as typed.
    pub text: String,
    /// A UUID (RFC 9562: 8-4-4-4-12 hexadecimal digits), in lower case.
    pub uuid: Option<String>,
    /// A plain decimal number, written out (`12.50`).
    pub number: Option<String>,
    /// A whole number that fits a 64-bit column.
    pub integer: Option<i64>,
    /// A day (`2026-11-29`), read from ISO 8601 (`2026-11-29`, the day of `2026-11-29T10:00`), `2026/11/29` or `29.11.2026`, and from a day
    /// with slashes and the year last (`29/11/2026`, `11/29/2026`) in the order of the person (issue #292).
    pub day: Option<String>,
    /// `true`, `yes` or `false`, `no`.
    pub boolean: Option<bool>,
}

fn is_uuid(t: &str) -> bool {
    let groups: Vec<&str> = t.split('-').collect();
    let sizes = [8, 4, 4, 4, 12];
    groups.len() == 5
        && groups
            .iter()
            .zip(sizes)
            .all(|(g, n)| g.len() == n && g.chars().all(|c| c.is_ascii_hexdigit()))
}

/// The numbers of `t` between `sep`, when there are three and each is only digits.
fn numbers(t: &str, sep: char) -> Option<Vec<&str>> {
    let p: Vec<&str> = t.split(sep).collect();
    (p.len() == 3
        && p.iter()
            .all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit())))
    .then_some(p)
}

/// The day of `t`: the forms every order reads, then `d/m/y` or `m/d/y` (a day and a month of one or two digits, a year of four) in `order`.
fn day_of(t: &str, order: DateOrder) -> Option<Date> {
    let date_part = t.split_once(['T', ' ']).map_or(t, |(d, _)| d);
    let n = |x: &str| x.parse::<u32>().ok();
    if let Some(p) = numbers(date_part, '-')
        .or_else(|| numbers(date_part, '/'))
        .filter(|p| p[0].len() == 4 && p[1].len() == 2 && p[2].len() == 2)
    {
        return DateOrder::Ymd.day(n(p[0])?, n(p[1])?, n(p[2])?);
    }
    if let Some(p) =
        numbers(date_part, '.').filter(|p| p[0].len() == 2 && p[1].len() == 2 && p[2].len() == 4)
    {
        return DateOrder::Dmy.day(n(p[0])?, n(p[1])?, n(p[2])?);
    }
    let p = numbers(date_part, '/')
        .filter(|p| p[0].len() <= 2 && p[1].len() <= 2 && p[2].len() == 4)
        .filter(|_| order != DateOrder::Ymd)?;
    order.day(n(p[0])?, n(p[1])?, n(p[2])?)
}

/// What the term could be, for a person who writes a day in `order` ([`DateOrder::Ymd`] when that is not known).
pub fn shape(term: &str, order: DateOrder) -> Shape {
    let t = term.trim();
    let number = Decimal::parse(t)
        .filter(|_| !t.is_empty() && t != "." && t.chars().any(|c| c.is_ascii_digit()));
    Shape {
        text: term.to_string(),
        uuid: is_uuid(t).then(|| t.to_lowercase()),
        number: number.as_ref().map(Decimal::text),
        integer: t.parse::<i64>().ok().filter(|_| !t.starts_with('+')),
        day: day_of(t, order).map(Date::iso),
        boolean: match t.to_lowercase().as_str() {
            "true" | "yes" => Some(true),
            "false" | "no" => Some(false),
            _ => None,
        },
    }
}

/// Escape a term for `LIKE` and `ILIKE` (`\`, `%` and `_` mean themselves), so it is matched as typed.
pub fn like_escaped(term: &str) -> String {
    let mut out = String::with_capacity(term.len());
    for c in term.chars() {
        if matches!(c, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn folded(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// The text cut into parts, each with whether it matches a term (case does not matter). Every place where a term occurs is marked, so terms that
/// overlap or touch make one part. Joined, the parts are the text.
pub fn segments(text: &str, terms: &[String]) -> Vec<(String, bool)> {
    let chars: Vec<char> = text.chars().collect();
    let low: Vec<char> = chars.iter().copied().map(folded).collect();
    let mut marked = vec![false; chars.len()];
    let needles = terms
        .iter()
        .map(|t| t.chars().map(folded).collect::<Vec<char>>());
    for needle in needles.filter(|n| !n.is_empty()) {
        for at in (0..low.len()).filter(|&at| low[at..].starts_with(&needle)) {
            marked[at..at + needle.len()]
                .iter_mut()
                .for_each(|m| *m = true);
        }
    }
    let mut out: Vec<(String, bool)> = Vec::new();
    for (c, m) in chars.into_iter().zip(marked) {
        match out.last_mut() {
            Some((part, same)) if *same == m => part.push(c),
            _ => out.push((c.to_string(), m)),
        }
    }
    out
}

/// A UUID as the search matches it: the whole value, and only when a term is that UUID (case does not matter); a letter or a group of it is
/// never a match, so the admin marks the whole value or nothing.
pub fn uuid_segments(text: &str, terms: &[String]) -> Vec<(String, bool)> {
    let value = text.trim().to_lowercase();
    let hit = terms
        .iter()
        .any(|t| shape(t, DateOrder::Ymd).uuid.is_some_and(|u| u == value));
    vec![(text.to_string(), hit)]
}

/// A field of another collection that a search goes through: the field of this collection that holds the link, the related collection, and the field
/// that names an item of it (the title field). The service fills it in with the fields the caller may read, so a search never goes through a
/// column the caller may not see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Through {
    pub field: String,
    pub collection: String,
    pub display: String,
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
