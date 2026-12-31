//! Which binding a name means at a place of a function (issue #1791): the last `let`, `for`, closure parameter or arm of a `match` before
//! it whose block still holds the place.

use super::origins::until;
use super::{is_word, offset, word};
use crate::icon_buttons::scan::{after_matching, code_chars};
use std::ops::Range;

/// A place that gives names a value.
pub(super) struct Bound<'a> {
    /// The value, when the pattern is one name; None when the name is only a part of what is bound (`(schema, n)`), or the parameter of a
    /// closure.
    pub value: Option<&'a str>,
    /// Where in the text the names have this value.
    pub seen: Range<usize>,
}

/// The binding that `name` means at the position `at` of `text`; only those inside of `body` count.
pub(super) fn binding<'a>(
    text: &'a str,
    name: &str,
    body: &Range<usize>,
    at: usize,
) -> Option<Bound<'a>> {
    let mut all = lets(text, name);
    all.extend(loops(text, name));
    all.extend(closures(text, name));
    all.extend(arms(text, name));
    let meant = all
        .into_iter()
        .filter(|b| body.contains(&b.seen.start) && b.seen.contains(&at));
    meant.max_by_key(|b| b.seen.start)
}

/// Does `pattern` hold `name` as a whole word? A label (`schema: own`), a path or a text that says the name counts too: then a name is
/// reported that a compiler would tell apart, and none is missed.
fn names(pattern: &str, name: &str) -> bool {
    pattern.split(|c| !is_word(c)).any(|w| w == name)
}

/// Is `pattern` the name alone (`schema`, `mut schema`, `schema: &str`)?
pub(super) fn alone(pattern: &str, name: &str) -> bool {
    let rest = pattern.trim_start().trim_start_matches("mut ");
    let after = rest[word(rest).len()..].trim_start();
    word(rest) == name && (after.is_empty() || after.starts_with(':') && !after.starts_with("::"))
}

/// The binding of `value` to `pattern` that is seen in the piece `seen` of `text`; None when `name` is not in the pattern.
fn bound<'a>(
    text: &str,
    name: &str,
    (pattern, value): (&str, Option<&'a str>),
    seen: &str,
) -> Option<Bound<'a>> {
    let from = offset(text, seen);
    names(pattern, name).then(|| Bound {
        value: value.filter(|_| alone(pattern, name)),
        seen: from..from + seen.len(),
    })
}

/// What stands after each `keyword` of `text`, and what before it.
fn after<'a>(text: &'a str, keyword: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    let found = text.match_indices(keyword);
    let split = found.map(|(i, _)| (&text[..i], &text[i + keyword.len()..]));
    split.filter(|(head, _)| !head.ends_with(is_word))
}

/// The start of `text` up to the end of the block that it leads to; empty for a condition without a block. The braces in the
/// pattern of a further `let` (`&& let Env { id, .. } = env {`) are not that block.
fn through_block(text: &str) -> &str {
    let open = until(text, "{").len();
    if let Some(next) = text[..open].rfind("&& let ") {
        let value = next + until(&text[next..], "=").len();
        &text[..value + through_block(&text[value..]).len()]
    } else if text[open..].starts_with('{') {
        &text[..after_matching(text, open)]
    } else {
        &text[..0]
    }
}

/// The start of `text` up to the first `&&` that stands in no bracket and no text.
fn before_and(text: &str) -> &str {
    let mut depth = 0;
    for (i, c) in code_chars(text) {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '&' if depth == 0 && text[i..].starts_with("&&") => return &text[..i],
            _ => {}
        }
    }
    text
}

/// The bindings by `let`: seen to the end of the block around it, or, after `if` and `while`, in the rest of the condition and the block
/// that follows.
fn lets<'a>(text: &'a str, name: &str) -> Vec<Bound<'a>> {
    let found = after(text, "let ").filter_map(|(head, rest)| {
        let pattern = until(rest, "=;");
        let value = rest[pattern.len()..].strip_prefix('=');
        let value = value.unwrap_or(&rest[pattern.len()..][..0]);
        let head = head.trim_end();
        let asked = ["if", "while", "&&"]
            .iter()
            .any(|word| head.ends_with(word));
        let value = if asked {
            before_and(until(value, "{"))
        } else {
            until(value, ";")
        };
        let rest = &value[value.len()..];
        let tail = &text[offset(text, rest)..];
        let seen = if asked {
            through_block(tail)
        } else {
            until(tail, "")
        };
        bound(text, name, (pattern, Some(value)), seen)
    });
    found.collect()
}

/// The bindings by `for`: seen in the block of the loop.
fn loops<'a>(text: &'a str, name: &str) -> Vec<Bound<'a>> {
    let found = after(text, "for ").filter_map(|(_, rest)| {
        let (pattern, tail) = until(rest, ";").split_once(" in ")?;
        let value = until(tail, "{");
        // `impl Drop for Env {` is no loop, although one may stand in its block.
        let whole = pattern.matches('{').count() == pattern.matches('}').count();
        let seen = through_block(&text[offset(text, value) + value.len()..]);
        whole.then(|| bound(text, name, (pattern, Some(value)), seen))?
    });
    found.collect()
}

/// Does a `|` after `head` open the parameters of a closure? After a value it is an operator, or parts two patterns.
pub(super) fn opens_closure(head: &str) -> bool {
    let head = head.trim_end();
    let keyword = ["move", "async", "return", "mut"];
    keyword.iter().any(|word| head.ends_with(word))
        || !head.ends_with(|c| is_word(c) || ")]}\"'?|".contains(c))
}

/// The parameters of closures: seen in the closure, which ends at a comma, a `;` or the bracket around it.
pub(super) fn closures<'a>(text: &'a str, name: &str) -> Vec<Bound<'a>> {
    let mut found = vec![];
    let mut bars = code_chars(text).filter(|(_, c)| *c == '|').map(|(i, _)| i);
    while let Some(open) = bars.next() {
        if !opens_closure(&text[..open]) {
            continue;
        }
        let Some(close) = bars.next() else {
            break;
        };
        // The first bar may stay in the pattern: only the words of a pattern without a value are read.
        let (pattern, inside) = (&text[open..close], &text[close + 1..]);
        // A comma in the type of the result (`-> Result<(), Error> {`) does not end the closure: a block follows it.
        let typed = inside.trim_start().starts_with("->");
        let result = if typed { until(inside, "{").len() } else { 0 };
        let end = result + until(&inside[result..], ",;").len();
        found.extend(bound(text, name, (pattern, None), &inside[..end]));
    }
    found
}

/// The pattern that `head` ends with, with its guard: back to the arm before it or to the brace of the `match`.
pub(super) fn last_pattern(head: &str) -> &str {
    let mut depth = 0usize;
    let code: Vec<_> = code_chars(head).collect();
    for (i, c) in code.into_iter().rev() {
        let after = &head[i + c.len_utf8()..];
        let next = after.trim_start();
        match c {
            // The block of the arm before.
            '}' if depth == 0
                && !next.is_empty()
                && !next.starts_with("| ")
                && !next.starts_with("if ") =>
            {
                return after
            }
            ')' | ']' | '}' => depth += 1,
            '(' | '[' | '{' | ',' | ';' if depth == 0 => return after,
            '(' | '[' | '{' => depth -= 1,
            _ => {}
        }
    }
    head
}

/// The names in the arms of a `match`: seen in the guard and after the `=>`.
pub(super) fn arms<'a>(text: &'a str, name: &str) -> Vec<Bound<'a>> {
    let found = text.match_indices("=>").filter_map(|(i, _)| {
        let whole = last_pattern(&text[..i]);
        let guard = [" if ", "\nif "].iter().find_map(|word| whole.find(word));
        let pattern = &whole[..guard.unwrap_or(whole.len())];
        let inside = text[i + 2..].trim_start();
        let end = if inside.starts_with('{') {
            after_matching(inside, 0)
        } else {
            until(inside, ",").len()
        };
        let from = offset(text, pattern) + pattern.len();
        let seen = &text[from..offset(text, inside) + end];
        bound(text, name, (pattern, None), seen)
    });
    found.collect()
}
