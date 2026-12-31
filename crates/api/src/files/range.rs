//! The part of a file a request asks for (issue #289): one `Range` of bytes (`bytes=2-5`, the suffix `bytes=-3`, the open `bytes=4-`), honoured
//! only while `If-Range` names the file's `ETag`. A range that is not one is ignored and the whole file is sent; two ranges and a range outside
//! the file are refused (`416`).

use axum::http::{header, HeaderMap};

/// What to send of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// All of it (`200`).
    Whole,
    /// `len` bytes from `start` on (`206`).
    Part { start: u64, len: u64 },
    /// Nothing: the range cannot be sent (`416`).
    Unsatisfiable,
}

/// What `request` asks for of a file of `size` bytes with this `etag`.
pub fn wanted(request: &HeaderMap, size: u64, etag: &str) -> Wanted {
    let text = |name| request.get(name).and_then(|v| v.to_str().ok());
    let Some(range) = text(header::RANGE) else {
        return Wanted::Whole;
    };
    // A part of another version of the file would not fit what the browser holds: it gets all of the file instead. Only a strong tag
    // matches; no `Last-Modified` is sent, so a date never does.
    // A value that cannot be read as text can never equal the tag, so it also gets all of the file.
    if let Some(given) = request.get(header::IF_RANGE) {
        if given.to_str().map_or(true, |tag| tag.trim() != etag) {
            return Wanted::Whole;
        }
    }
    let Some((unit, specs)) = range.trim().split_once('=') else {
        return Wanted::Whole;
    };
    if !unit.trim().eq_ignore_ascii_case("bytes") {
        return Wanted::Whole;
    }
    if specs.contains(',') {
        return Wanted::Unsatisfiable;
    }
    match bounds(specs.trim()) {
        None => Wanted::Whole,
        Some(found) => within(found, size),
    }
}

/// A range as it was written: `first-last`, `first-` or `-suffix`.
#[derive(Debug, Clone, Copy)]
enum Bounds {
    From(u64, Option<u64>),
    Last(u64),
}

/// The bounds of one range, or None when it is not one.
fn bounds(spec: &str) -> Option<Bounds> {
    let number = |t: &str| {
        (!t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()))
            .then(|| t.parse::<u64>().ok())
            .flatten()
    };
    let (first, last) = spec.split_once('-')?;
    match (first, last) {
        ("", suffix) => number(suffix).map(Bounds::Last),
        (first, "") => number(first).map(|f| Bounds::From(f, None)),
        (first, last) => {
            let (f, l) = (number(first)?, number(last)?);
            (f <= l).then_some(Bounds::From(f, Some(l)))
        }
    }
}

/// The part of a file of `size` bytes the bounds name, or Unsatisfiable when none of it is in the file.
fn within(found: Bounds, size: u64) -> Wanted {
    let (start, end) = match found {
        Bounds::Last(0) => return Wanted::Unsatisfiable,
        Bounds::Last(n) => (size.saturating_sub(n), size),
        Bounds::From(first, last) => (first, last.map_or(size, |l| l.saturating_add(1).min(size))),
    };
    if start >= size {
        return Wanted::Unsatisfiable;
    }
    Wanted::Part {
        start,
        len: end - start,
    }
}

#[cfg(test)]
#[path = "range_tests.rs"]
mod tests;
