//! A script of the self-test driver never uses an element it did not check for (issue #1673). A page that draws a part of itself
//! anew leaves no element for a moment, and `document.querySelector(…).scrollIntoView()` then stops with a `TypeError` that names
//! neither the element nor the cause. Closest existing test: `no_shipped_admin_code_reads_a_value_by_a_key` in
//! `json_key_reads.rs` is the same kind of source rule over another tree and pattern, so this file is its own.

use headla_arch::source_scan::files;

const LOOKUP: &str = "document.querySelector(";

fn driver_sources() -> Vec<(String, String)> {
    let mut all = files("crates/check/src/driver", &["rs"]);
    all.extend(
        files("crates/check/src", &["rs"])
            .into_iter()
            .filter(|(p, _)| p.ends_with("/driver.rs")),
    );
    all.into_iter()
        .filter(|(p, _)| !p.ends_with("_tests.rs"))
        .collect()
}

/// The text after the `(` at `open`, up to and with its matching `)`: the end of the call.
fn call_end(text: &str, open: usize) -> usize {
    let mut depth = 0usize;
    for (i, c) in text[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return open + i + 1;
                }
            }
            _ => {}
        }
    }
    text.len()
}

/// The name a lookup is kept in (`const el = document.querySelector(…)`, also `let` and `var`), when it is.
fn kept_as(before: &str) -> Option<&str> {
    let name = before.trim_end().strip_suffix('=')?.trim_end();
    let word = name.rsplit(' ').next()?;
    let keyword = name.strip_suffix(word)?.trim_end();
    ["const", "let", "var"]
        .iter()
        .any(|k| keyword.ends_with(k))
        .then_some(word)
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// Where `name` is first used in `text` as a whole word (`el` is not `element`).
fn first_use(text: &str, name: &str) -> Option<usize> {
    text.match_indices(name).map(|(i, _)| i).find(|&i| {
        !text[..i].chars().next_back().is_some_and(is_ident)
            && !text[i + name.len()..].chars().next().is_some_and(is_ident)
    })
}

/// A kept lookup is used before its check when the first use of the name is not the check `if (!name)` (or `if (!name ||`): a
/// use like `if (!name.disabled)` reads the element itself and throws on a missing one.
fn used_before_check(rest: &str, name: &str) -> bool {
    first_use(rest, name).is_some_and(|i| {
        let after = &rest[i + name.len()..];
        !(rest[..i].ends_with("if (!") && (after.starts_with(')') || after.starts_with(" ||")))
    })
}

/// `path:line` of each lookup that is used without a check for nothing: a call on it (`.` or `[` right after, also through
/// closing brackets as in `(document.querySelector(…)).focus()`) or a kept name whose first use is not its check.
fn unchecked(sources: &[(String, String)]) -> Vec<String> {
    let mut found = vec![];
    for (path, text) in sources {
        for (at, _) in text.match_indices(LOOKUP) {
            let end = call_end(text, at + LOOKUP.len() - 1);
            let after = text[end..].trim_start_matches(|c: char| c == ')' || c.is_whitespace());
            let direct = after.starts_with(['.', '[']);
            let chained = text[end..].starts_with("?.");
            let kept = !chained
                && kept_as(&text[..at]).is_some_and(|name| used_before_check(&text[end..], name));
            if direct || kept {
                let line = text[..at].matches('\n').count() + 1;
                found.push(format!("{path}:{line}"));
            }
        }
    }
    found
}

fn file(text: &str) -> Vec<(String, String)> {
    vec![("d.rs".to_string(), text.to_string())]
}

#[test]
fn no_driver_script_uses_an_element_it_did_not_check() {
    let sources = driver_sources();
    // A moved or renamed folder reads as empty: the rule would pass without reading anything.
    assert!(
        sources.iter().any(|(_, t)| t.contains(LOOKUP)),
        "no driver source with a lookup was read"
    );
    assert!(
        sources.iter().any(|(p, _)| p.ends_with("/driver.rs")),
        "driver.rs was not read"
    );
    assert_eq!(unchecked(&sources), Vec::<String>::new());
}

#[test]
fn a_call_on_a_lookup_and_a_name_that_is_not_checked_are_found() {
    let text = "a\n\"document.querySelector({s:?}).focus()\"\n\"const el = document.querySelector({s:?}); el.focus();\"\n\
                \"document.querySelector(f(x)) [0]\"\n\"(document.querySelector({s:?})).focus()\"\n\
                \"let el = document.querySelector({s:?}); el.focus();\"\n\"var el = document.querySelector({s:?}); el.focus();\"\n";
    assert_eq!(
        unchecked(&file(text)),
        ["d.rs:2", "d.rs:3", "d.rs:4", "d.rs:5", "d.rs:6", "d.rs:7"]
    );
}

#[test]
fn a_name_used_before_its_check_or_checked_under_a_longer_name_is_found() {
    let text = "\"const el = document.querySelector({s:?}); el.focus(); if (!el) return null;\"\n\
                \"const el = document.querySelector({s:?}); if (!element) return null; el.focus();\"\n";
    assert_eq!(unchecked(&file(text)), ["d.rs:1", "d.rs:2"]);
}

#[test]
fn a_check_that_reads_the_element_itself_is_not_a_check() {
    let text = "\"const el = document.querySelector({s:?}); if (!el.disabled) el.focus();\"\n\
                \"const el = document.querySelector({s:?}); if (!el || el.hidden) return null;\"\n";
    assert_eq!(unchecked(&file(text)), ["d.rs:1"]);
}

#[test]
fn a_call_on_the_next_line_is_found() {
    let text = "\"document.querySelector({s:?})\n    .focus()\"\n\"(document.querySelector({s:?})\n\t).focus()\"\n";
    assert_eq!(unchecked(&file(text)), ["d.rs:1", "d.rs:3"]);
}

#[test]
fn a_checked_lookup_is_not_found() {
    let text = "\"const el = document.querySelector({s:?}); if (!el) return null; el.focus();\"\n\
                \"document.querySelector({s:?})?.focus()\"\n\"!document.querySelector('.x')\"\n\
                \"(document.querySelector({s:?}) || {}).innerText\"\n\"document.querySelectorAll('a').length\"\n\
                \"const r = document.querySelector({s:?})?.getBoundingClientRect(); r && r.x\"\n";
    assert_eq!(unchecked(&file(text)), Vec::<String>::new());
}
