//! What a refusal says about a formula the engine cannot read (issue #1754). The engine names every fault it finds, each with its whole line,
//! so a formula of 1000 wrong characters would be answered with more than a megabyte. The refusal names one fault, and all it repeats of
//! the formula are [`TOLD_CHARS`] characters: the words the engine quotes and the part of the line around the fault.

use crate::items::{told, told_within, TOLD_CHARS};
use cel::{ParseError, ParseErrors};

/// The most characters of the formula that the words of the engine repeat; the line around the fault has the rest.
const QUOTED_CHARS: usize = 24;

/// How the engine starts and ends the text of the formula in its words. What it expected in its place follows the first two.
const QUOTES: [(&str, &str); 5] = [
    ("extraneous input '", "' expecting "),
    ("mismatched input '", "' expecting "),
    ("no viable alternative at input '", "'"),
    ("token recognition error at: '", "'"),
    (" at '", "'"),
];

/// The sentence for the formula `text` that the engine refused with `errors`: its first error of the grammar, since the others only follow
/// from one, or else its first error.
pub(super) fn sentence(text: &str, errors: &ParseErrors) -> String {
    let of_grammar = |e: &&ParseError| e.msg.starts_with("Syntax error: ");
    let grammar = errors.errors.iter().find(of_grammar);
    let Some(fault) = grammar.or(errors.errors.first()) else {
        return "The formula cannot be read.".into();
    };
    let (line, column) = fault.pos;
    let (words, room) = words(&fault.msg);
    let said = format!("The formula cannot be read: ERROR: <input>:{line}:{column}: {words}");
    let place = |n: isize| usize::try_from(n).ok()?.checked_sub(1);
    let written = place(line).and_then(|n| text.lines().nth(n));
    match (written, place(column)) {
        (Some(written), Some(at)) => format!("{said}\n{}", around(written, at, room)),
        _ => said,
    }
}

/// The words of the engine with the text of the formula in them cut, and how many characters the refusal may still repeat.
fn words(msg: &str) -> (String, usize) {
    // The first start and the last end are the engine's own, whatever words the formula holds.
    let starts = QUOTES.iter().filter_map(|(start, end)| {
        let at = msg.find(start)?;
        Some((at, at + start.len(), end))
    });
    let quote = starts.min().and_then(|(_, open, end)| {
        let close = open + msg[open..].rfind(*end)?;
        Some((open, close))
    });
    let Some((open, close)) = quote else {
        return (told(msg), TOLD_CHARS);
    };
    let quoted = &msg[open..close];
    let cut = told_within(quoted, QUOTED_CHARS);
    let room = TOLD_CHARS - quoted.chars().count().min(QUOTED_CHARS);
    (format!("{}{cut}{}", &msg[..open], &msg[close..]), room)
}

/// At most `room` characters of the `line` around the place `at`, with `…` where it is cut, and a mark under that place.
fn around(line: &str, at: usize, room: usize) -> String {
    let length = line.chars().count();
    let start = at.saturating_sub(room / 2).min(length.saturating_sub(room));
    let part: String = line.chars().skip(start).take(room).collect();
    let before = if start > 0 { "…" } else { "" };
    let after = if start + room < length { "…" } else { "" };
    let dots = ".".repeat(at - start + before.chars().count());
    format!("| {before}{part}{after}\n| {dots}^")
}
