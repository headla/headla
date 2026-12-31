//! The rule that every date the admin draws with a time and a zone is isolated from the text around it (issues #1834, #1938).
//!
//! The scan follows the value, not a list of names: a *source* is a call of a formatter of `i18n/dates.rs` that writes a zone (however it is
//! imported) or of a function that returns such a text; a variable made from a source is a date too. A date is *drawn plain* when it is put
//! in a string (`"{at}"`), in a block (`{ at }`) or as the value of a pair (`(label, at)`) without an isolator around that one value:
//! `isolate(…)`, `MomentText { … }`, `date_cell(…)` or a function that does one of them. Dates that only go to a tooltip or an export
//! (passed as an argument, returned) are not drawn here and stay unmarked.

/// Functions of `i18n/dates.rs` that write no zone.
pub const NO_ZONE: [&str; 3] = ["from_name", "calendar_day", "relative"];

/// What isolates a date by itself.
const ISOLATORS: [&str; 3] = ["isolate", "MomentText", "date_cell"];

/// The names of the formatters that write a zone: every `pub fn` of `dates.rs` but [`NO_ZONE`].
pub fn zone_formatters(dates_source: &str) -> Vec<String> {
    let names = dates_source.lines().filter_map(|l| {
        let rest = l.trim_start().strip_prefix("pub fn ")?;
        Some(rest.split('(').next()?.to_string())
    });
    names.filter(|n| !NO_ZONE.contains(&n.as_str())).collect()
}

mod text;
use text::*;

fn isolator_names(found: &[String]) -> Vec<String> {
    let base = ISOLATORS.iter().map(|s| s.to_string());
    base.chain(found.iter().cloned()).collect()
}

/// Where `name` is drawn plain inside `range` of `code`: interpolated in a string, a pair's value or a child block, outside an isolator.
fn drawn_uses(code: &str, name: &str, range: (usize, usize), isol: &[String]) -> Vec<usize> {
    words(&code[range.0..range.1], name)
        .map(|at| at + range.0)
        .filter(|&at| {
            let end = at + name.len();
            let inside = in_string(code, at);
            let interpolated =
                inside && code[..at].ends_with('{') && code[end..].starts_with(['}', ':', '.']);
            (interpolated || (!inside && is_pair_value_or_block(code, at, end)))
                && !isolated(code, at, isol)
        })
        .collect()
}

/// The names that hold a date: made from a source, or from another such name, in a `let` that has no isolator.
fn tainted_names(code: &str, sources: &[(usize, usize)], isol: &[String]) -> Vec<String> {
    let mut tainted: Vec<String> = vec![];
    for &(at, end) in sources.iter().filter(|&&(at, _)| !isolated(code, at, isol)) {
        let statement = &code[start_of(code, at, false)..end_of(code, at, false)];
        let made = bound(statement)
            .into_iter()
            .filter(|(_, v)| v.contains(&code[at..end]));
        tainted.extend(made.map(|(n, _)| n));
    }
    for _ in 0..4 {
        for (let_at, _) in code.match_indices("let ") {
            let statement = &code[let_at..end_of(code, let_at, false)];
            if isol.iter().any(|n| words(statement, n).next().is_some()) {
                continue;
            }
            for (name, value) in bound(statement) {
                if !tainted.contains(&name)
                    && tainted.iter().any(|t| words(&value, t).next().is_some())
                {
                    tainted.push(name);
                }
            }
        }
    }
    tainted
}

/// The problems of one file's code (before its tests): each date drawn plain, or handed to a parameter that draws its text plain
/// (`plain_params`), with its line.
pub fn plain_dates(
    code: &str,
    formatters: &[String],
    wrappers: &[String],
    isolators: &[String],
    plain_params: &[(String, usize)],
) -> Vec<String> {
    let isol = isolator_names(isolators);
    let sources: Vec<(usize, usize)> = formatters
        .iter()
        .map(|n| (n, true))
        .chain(wrappers.iter().map(|n| (n, false)))
        .filter(|(n, _)| applies(code, n))
        .flat_map(|(n, f)| calls(code, n, f))
        .collect();
    let line = |at: usize| code[..at].matches('\n').count() + 1;
    let mut out = vec![];
    for &(at, end) in sources
        .iter()
        .filter(|&&(at, _)| !isolated(code, at, &isol))
    {
        if in_string(code, at) || is_pair_value_or_block(code, at, end) {
            out.push(format!("line {}: a date is drawn as plain text", line(at)));
        }
    }
    let tainted = tainted_names(code, &sources, &isol);
    for name in &tainted {
        for at in drawn_uses(code, name, (0, code.len()), &isol) {
            out.push(format!(
                "line {}: the date `{name}` is drawn as plain text",
                line(at)
            ));
        }
    }
    let holds_date = |from: usize, to: usize| {
        sources.iter().any(|&(at, _)| at >= from && at < to)
            || tainted
                .iter()
                .any(|t| words(&code[from..to], t).next().is_some())
    };
    for (name, index) in plain_params.iter().filter(|(n, _)| applies(code, n)) {
        for (at, end) in calls(code, name, false) {
            let open = at + code[at..].find('(').unwrap_or(0);
            let args =
                split_top(&code[open + 1..end.min(code.len()).saturating_sub(1).max(open + 1)]);
            let Some(arg) = args.get(*index) else {
                continue;
            };
            let from = arg.as_ptr() as usize - code.as_ptr() as usize;
            if holds_date(from, from + arg.len()) && !isolated(code, from + arg.len() - 1, &isol) {
                out.push(format!(
                    "line {}: a date goes to `{name}`, which draws it as plain text",
                    line(at)
                ));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The functions of `code` with a parameter of text type that the body draws plain: the function and the place of the parameter. A date
/// handed to it is drawn plain there, whatever the caller calls it (the "When" row of a panel gets its text as an argument).
pub fn plain_params(code: &str, isolators: &[String]) -> Vec<(String, usize)> {
    let isol = isolator_names(isolators);
    let mut found = vec![];
    for (at, _) in code.match_indices("fn ") {
        let Some(open) = code[at..].find('(').map(|n| at + n) else {
            continue;
        };
        let Some(body_at) = code[open..].find('{').map(|n| open + n) else {
            continue;
        };
        let name = code[at + 3..open].trim();
        let params = &code[open + 1..close_of(code, open).saturating_sub(1).max(open + 1)];
        let body = (body_at, close_of(code, body_at));
        let texts = split_top(params)
            .into_iter()
            .filter(|p| !p.contains("self"));
        for (index, param) in texts.enumerate() {
            let Some((pname, ty)) = param.split_once(':') else {
                continue;
            };
            let pname = pname.trim().trim_start_matches("mut ");
            if ty.contains("String") && !drawn_uses(code, pname, body, &isol).is_empty() {
                found.push((name.to_string(), index));
            }
        }
    }
    found
}

/// The functions of `code` that return a text (`-> String`, `-> Option<String>`, a pair of them) and call a source (they are wrappers) or an
/// isolator (they are isolators). The tail of a body is the next function or the end of its block.
pub fn functions_of_kind(
    code: &str,
    formatters: &[String],
    known_wrappers: &[String],
    isolators: &[String],
) -> (Vec<String>, Vec<String>) {
    let (mut wrappers, mut isolating) = (vec![], vec![]);
    for (at, _) in code.match_indices("fn ") {
        let Some(head_end) = code[at..].find('{').map(|n| at + n) else {
            continue;
        };
        let head = &code[at..head_end];
        let name = head[3..]
            .split(['(', '<'])
            .next()
            .unwrap_or_default()
            .trim();
        if name.is_empty()
            || !head
                .split("-> ")
                .nth(1)
                .is_some_and(|r| r.contains("String"))
        {
            continue;
        }
        let body = &code[head_end..close_of(code, head_end)];
        let called = |names: &[String], formatter: bool| {
            names
                .iter()
                .any(|n| applies(code, n) && !calls(body, n, formatter).is_empty())
        };
        if called(isolators, false) || ISOLATORS.iter().any(|i| words(body, i).next().is_some()) {
            isolating.push(name.to_string());
        } else if called(formatters, true) || called(known_wrappers, false) {
            wrappers.push(name.to_string());
        }
    }
    (wrappers, isolating)
}

#[cfg(test)]
#[path = "date_scan_tests.rs"]
mod tests;
