//! What is wrong with `docs/limits.md`, compared with the constants of the code (issue #1509).
//!
//! A table of limits has the columns "Limit" (the second) and "In the code" (the last). The numbers of the one are those of the constants
//! that the other names, in the same order. No other number stands on the page, because nothing would check it: a number is written in
//! such a table, and the text speaks of it in words.

use super::{is_limit_name, Constant};
use crate::docs::{cells, ticks};
use std::collections::{BTreeMap, BTreeSet};

/// How much a unit behind a number makes of it: bytes, or seconds as [`Constant::value`] has them.
fn unit(word: &str) -> u64 {
    match word {
        "KiB" => 1024,
        "MiB" => 1024 * 1024,
        "MB" => 1_000_000,
        "minute" | "minutes" => 60,
        "hour" | "hours" => 3600,
        "day" | "days" => 24 * 3600,
        "year" | "years" => 365 * 24 * 3600,
        _ => 1,
    }
}

/// The numbers of a text with their units: `10 MiB, 5 minutes` gives 10,485,760 and 300. One that cannot be read is None.
fn numbers(text: &str) -> Vec<Option<u64>> {
    let words: Vec<&str> = text
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .collect();
    let after = words.iter().skip(1).copied().chain([""]);
    words
        .iter()
        .zip(after)
        .filter(|(word, _)| word.starts_with(|c: char| c.is_ascii_digit()))
        .map(|(word, next)| {
            let number: u64 = word.replace(',', "").parse().ok()?;
            number.checked_mul(unit(next))
        })
        .collect()
}

/// A text as a reader sees it, without what is in backticks and without the addresses of the links.
fn plain(text: &str) -> String {
    let words: String = text.split('`').step_by(2).collect();
    let mut parts = words.split("](");
    let first = parts.next().unwrap_or_default().to_string();
    let rest = parts.filter_map(|p| p.split_once(')').map(|(_, after)| after));
    first + &rest.collect::<Vec<_>>().join(" ")
}

/// The number that stands in the text of `line`, where nothing checks it.
fn loose(line: &str) -> Option<String> {
    let found = !numbers(&plain(line)).is_empty();
    found.then(|| format!("a number outside the column \"Limit\": {line}"))
}

/// What is wrong with one row of a table of limits; the constants it names go into `named`.
fn row(
    cells: &[&str],
    constants: &BTreeMap<String, Constant>,
    named: &mut BTreeSet<String>,
) -> Vec<String> {
    let [what, limit, others @ .., code] = cells else {
        return vec![format!("a row with too few columns: {cells:?}")];
    };
    let names = ticks(code);
    let mut wrong: Vec<String> = [what]
        .into_iter()
        .chain(others)
        .filter_map(|cell| loose(cell))
        .collect();
    let mut values = vec![];
    for name in &names {
        match constants.get(name).and_then(|c| c.value) {
            Some(value) => values.push(Some(value)),
            None => wrong.push(format!("{what}: {name} is no constant with a number")),
        }
    }
    if values.is_empty() || numbers(limit) != values {
        wrong.push(format!(
            "{what}: the page says \"{limit}\", the code {values:?}"
        ));
    }
    named.extend(names);
    wrong
}

/// Is this public constant one that says by its name that it is a limit? Those of the self-test (`crates/check`) say how long a step waits,
/// which limits no caller.
fn is_limit(id: &str, constant: &Constant) -> bool {
    let name = id.rsplit(':').next().unwrap_or_default();
    constant.public && !id.starts_with("check::") && is_limit_name(name)
}

/// What is wrong with `page`: a number that is not the one of the code, and a public limit that is neither on the page nor in `internal`.
pub fn faults(
    page: &str,
    constants: &BTreeMap<String, Constant>,
    internal: &[(&str, &str)],
) -> Vec<String> {
    let (mut wrong, mut named) = (vec![], BTreeSet::new());
    let mut of_limits = false;
    for line in page.lines() {
        let row_cells = cells(line);
        let head = row_cells.last() == Some(&"In the code");
        of_limits = head || (of_limits && !row_cells.is_empty());
        if head || line.starts_with("|--") {
            continue;
        }
        if of_limits {
            wrong.extend(row(&row_cells, constants, &mut named));
        } else {
            wrong.extend(loose(line));
        }
    }
    let limits: BTreeSet<&String> = constants
        .iter()
        .filter(|(id, c)| is_limit(id, c))
        .map(|(id, _)| id)
        .collect();
    let left_out: BTreeSet<String> = internal.iter().map(|(id, _)| id.to_string()).collect();
    for id in &limits {
        if !named.contains(*id) && !left_out.contains(*id) {
            wrong.push(format!("{id} is not on the page"));
        }
    }
    for id in &left_out {
        if named.contains(id) || !limits.contains(id) {
            wrong.push(format!("{id} does not belong on the list of internal ones"));
        }
    }
    wrong
}
