//! The lines of `object_ids.table`: the route, who reaches the object, the address and the body. A route that takes an ID and has no line
//! with a `<name>` in its place is a problem, and so is a line of a route the router does not have.

use super::judge::is_a_kind;

/// Who reaches an object of their own on a route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// The person and the API token of their role.
    Own,
    /// The person only.
    Person,
    /// Neither of them: whoever holds the right to the whole area.
    Area,
}

/// One line of the table.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// `METHOD /path`, as the router names it.
    pub route: String,
    pub reach: Reach,
    /// The issue of a known fault: the line has to fail as `expected` says until it is fixed.
    pub issue: Option<u32>,
    /// The kinds of [`Fault`](super::judge::Fault) the line has to show, and no other: those of the known fault, or the tables that a
    /// request saves in.
    pub expected: Vec<String>,
    /// The address asked, with a `<name>` for each ID.
    pub uri: String,
    /// The body, with `<name>` too; empty for none.
    pub body: String,
}

impl Line {
    /// Does the request save something for an ID the caller may not reach, as it does for a missing one?
    pub fn saves(&self) -> bool {
        self.issue.is_none() && !self.expected.is_empty()
    }
}

/// The names in `text`, in order, each once.
pub fn names(text: &str) -> Vec<String> {
    let found = text.split('<').skip(1).filter_map(|t| t.split_once('>'));
    let mut out: Vec<String> = vec![];
    for (name, _) in found {
        if !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// The second cell: who reaches the object, and what else the answers have to show (`own`, `own, saves headla_drafts`,
/// `own! #12: told apart, changed notes`).
fn access(cell: &str) -> Option<(Reach, Option<u32>, Vec<String>)> {
    let each = |list: &str, before: &str| -> Vec<String> {
        let parts = list.split(',').map(str::trim);
        parts.map(|part| format!("{before}{part}")).collect()
    };
    let (word, issue, expected) = if let Some((word, known)) = cell.split_once('!') {
        let (issue, faults) = known.trim().strip_prefix('#')?.split_once(':')?;
        (word, Some(issue.parse().ok()?), each(faults, ""))
    } else if let Some((word, tables)) = cell.split_once(", saves ") {
        (word, None, each(tables, "changed "))
    } else {
        (cell, None, vec![])
    };
    let reach = match word {
        "own" => Reach::Own,
        "person" => Reach::Person,
        "area" => Reach::Area,
        _ => return None,
    };
    expected
        .iter()
        .all(|kind: &String| is_a_kind(kind))
        .then_some((reach, issue, expected))
}

fn line(text: &str) -> Result<Line, String> {
    let cells: Vec<&str> = text.splitn(4, '|').map(str::trim).collect();
    let cell = |n: usize| cells.get(n).copied().unwrap_or_default();
    let (reach, issue, expected) = access(cell(1)).ok_or_else(|| {
        format!("{text}: say who reaches the object, and the issue and the faults of a known fault")
    })?;
    if !cell(2).starts_with('/') {
        return Err(format!("{text}: say which address is asked"));
    }
    if names(text).is_empty() {
        return Err(format!("{text}: the line names no object"));
    }
    Ok(Line {
        route: cell(0).into(),
        reach,
        issue,
        expected,
        uri: cell(2).into(),
        body: cell(3).into(),
    })
}

/// The lines of the table, or what is wrong with it.
pub fn parse(text: &str) -> Result<Vec<Line>, Vec<String>> {
    crate::matrix::table::read(text, line)
}

/// The parts of `path` that name an object: `(place, "{id}")`. A `{method}` is a way to sign in, which everyone may know.
fn ids(path: &str) -> impl Iterator<Item = (usize, &str)> {
    let parts = path.split('/').enumerate();
    parts.filter(|(_, part)| part.starts_with('{') && *part != "{method}")
}

/// Where the lines and the routes of a router differ: an ID of a route that no line replaces by a `<name>`, and a line without a route.
pub fn unnamed(lines: &[Line], routes: &[String]) -> Vec<String> {
    let mut out = vec![];
    for route in routes {
        let path = route.split(' ').nth(1).unwrap_or_default();
        for (place, id) in ids(path) {
            let named = lines.iter().filter(|l| l.route == *route).any(|l| {
                let asked = l.uri.split('?').next().unwrap_or_default();
                let part = asked.split('/').nth(place).unwrap_or_default();
                part.starts_with('<') && part.ends_with('>') && part != "<kept>"
            });
            if !named {
                out.push(format!("{route}: no line of the table tries {id}"));
            }
        }
    }
    let gone = lines.iter().filter(|l| !routes.contains(&l.route));
    out.extend(gone.map(|l| format!("{}: the router has no such route", l.route)));
    out
}
