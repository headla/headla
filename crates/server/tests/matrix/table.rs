//! The lines of `access_matrix.table`: the route, the status each caller gets, the address asked and the body. A line that says less, or
//! allows a status that hides whether the caller was let in, is a problem and never left out.

use super::callers::NAMES;

/// One line of the table.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// `METHOD /path`, as the router names it.
    pub route: String,
    /// The status the server answers each caller, in the order of [`NAMES`].
    pub expected: Vec<u16>,
    /// The address asked, with `<name>` for what is made fresh.
    pub uri: String,
    /// The body, with `<name>` too; empty for none.
    pub body: String,
}

/// Done, sent on, refused, hidden or in the way. A 400 (or 415, 422, 429, 5xx) says that the request failed for another reason than the
/// caller, and every credential of the matrix is a good one, so a 401 says the same.
fn allowed(status: u16) -> bool {
    matches!(status, 200..=299 | 303 | 403 | 404 | 409)
}

/// The status the server has to answer for a cell. `403(404)` is a known fault: the rule says the first, the server answers the second. Both
/// have to refuse, so the table cannot excuse a caller who is let in.
fn status(cell: &str) -> Option<u16> {
    let Some((rule, answered)) = cell.split_once('(') else {
        return cell.parse().ok().filter(|s| allowed(*s));
    };
    let answered = answered.strip_suffix(')')?;
    let refused = |s: &str| matches!(s, "403" | "404");
    (refused(rule) && refused(answered) && rule != answered)
        .then(|| answered.parse().ok())
        .flatten()
}

fn line(text: &str) -> Result<Line, String> {
    let cells: Vec<&str> = text.splitn(4, '|').map(str::trim).collect();
    let cell = |n: usize| cells.get(n).copied().unwrap_or_default().to_string();
    let route = cell(0);
    let words = cell(1);
    let expected: Vec<u16> = words.split_whitespace().filter_map(status).collect();
    if expected.len() != NAMES.len() || words.split_whitespace().count() != NAMES.len() {
        return Err(format!(
            "{route}: a line needs one allowed status for each of {NAMES:?}"
        ));
    }
    let path = route.split(' ').nth(1).unwrap_or_default().to_string();
    let uri = Some(cell(2)).filter(|u| !u.is_empty()).unwrap_or(path);
    let body = cell(3);
    Ok(Line {
        route,
        expected,
        uri,
        body,
    })
}

/// The lines of a table, each read with `line`, or what is wrong with them. An empty line and a comment (`#`) are left out.
pub fn read<T>(text: &str, line: fn(&str) -> Result<T, String>) -> Result<Vec<T>, Vec<String>> {
    let rows = text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let (good, bad): (Vec<_>, Vec<_>) = rows.map(line).partition(Result::is_ok);
    if bad.is_empty() {
        return Ok(good.into_iter().flatten().collect());
    }
    Err(bad.into_iter().filter_map(Result::err).collect())
}

/// The lines of the table, or what is wrong with it.
pub fn parse(text: &str) -> Result<Vec<Line>, Vec<String>> {
    read(text, line)
}

/// Where the lines and the routes of a router differ: a route without a line, a line without a route, and a second line of a route.
pub fn unmatched(lines: &[Line], routes: &[String]) -> Vec<String> {
    let count = |route: &str| lines.iter().filter(|l| l.route == route).count();
    let missing = routes.iter().filter(|r| count(r) == 0);
    let mut out: Vec<String> = missing
        .map(|r| format!("{r}: the table has no line for it"))
        .collect();
    for l in lines {
        if !routes.contains(&l.route) {
            out.push(format!("{}: the router has no such route", l.route));
        } else if count(&l.route) > 1 {
            out.push(format!("{}: the table has more than one line", l.route));
        }
    }
    out
}
