//! The access table (issue #1375): `crates/server/tests/access_matrix.table` says for every route of the API what each kind of caller gets,
//! and `crates/server/tests/access_matrix.rs` sends it. That test needs PostgreSQL; this rule needs only the two files, so a route
//! without a line is refused by the architecture tests already. The routes are those of the OpenAPI document in
//! `crates/api/tests/openapi.golden.json`, which `crates/api/tests/openapi_golden.rs` holds to the router.

use serde_json::Value;
use std::collections::BTreeSet;

/// The keys of a path of the document that are methods.
const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

/// Every route of the document whose description `keep` accepts, as `METHOD /path`.
fn routes_where(doc: &Value, keep: fn(&Value) -> bool) -> BTreeSet<String> {
    let paths = doc["paths"].as_object().into_iter().flatten();
    let named = paths.flat_map(|(path, item)| {
        let methods = METHODS
            .into_iter()
            .filter(move |m| item.get(*m).is_some_and(keep));
        methods.map(move |m| format!("{} {path}", m.to_uppercase()))
    });
    named.collect()
}

/// The routes of `doc` that no line of `table` names, and the lines that name no route of it.
pub fn problems(doc: &Value, table: &str) -> Vec<String> {
    let routes = routes_where(doc, |_| true);
    let lines = table
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let named: BTreeSet<String> = lines
        .map(|l| l.split('|').next().unwrap_or_default().trim().to_string())
        .collect();
    let missing = routes
        .difference(&named)
        .map(|r| format!("{r}: the access table does not say who may call it"));
    let unknown = named
        .difference(&routes)
        .map(|r| format!("{r}: the access table names a route the API does not have"));
    missing.chain(unknown).collect()
}

/// How a comment of the table names a cell where the server differs from the rule; the number of the issue follows.
const FAULT: &str = "known fault (issue #";

/// The comment of a group of lines (a group ends at an empty line), as one text.
fn comment(group: &str) -> String {
    let lines = group.lines().filter_map(|l| l.strip_prefix('#'));
    lines.map(str::trim).collect::<Vec<_>>().join(" ")
}

/// The first two cells of each line of `group`: the route and the statuses.
fn cells(group: &str) -> impl Iterator<Item = (&str, &str)> {
    let lines = group.lines().filter(|l| !l.starts_with('#'));
    lines.filter_map(|l| {
        let mut cells = l.split('|').map(str::trim);
        cells.next().zip(cells.next())
    })
}

/// The lines with a cell such as `403(404)`, a fault of the server the table lets pass, whose group does not name the issue that ends it.
pub fn untraced_faults(table: &str) -> Vec<String> {
    let named = |group: &&str| {
        let said = comment(group);
        let mut after = said.split(FAULT).skip(1);
        after.any(|a| a.starts_with(|c: char| c.is_ascii_digit()))
    };
    let untraced = table.split("\n\n").filter(|g| !named(g)).flat_map(cells);
    untraced
        .filter(|(_, statuses)| statuses.contains('('))
        .map(|(route, _)| format!("{route}: the comment above does not say \"{FAULT}<number>)\""))
        .collect()
}

/// Where `page` (the access rules, for people) leaves out a route that is open to everyone, or names one that is not. Open are the routes
/// that ask nobody who they are, which name no `security` in `doc` (`openapi_inputs.rs` holds a handler that reads its caller to naming
/// it), and those of the group "Open to everyone" of `table`, some of which read the caller and still answer everyone.
pub fn open_problems(doc: &Value, table: &str, page: &str) -> Vec<String> {
    let mut groups = table.split("\n\n");
    let Some(group) = groups.find(|g| comment(g).starts_with("Open to everyone")) else {
        return vec!["the access table has no group \"Open to everyone\"".into()];
    };
    let mut paragraphs = page.split("\n\n");
    let Some(said) = paragraphs.find(|p| p.starts_with("**Open to everyone**")) else {
        return vec!["the page has no list of the routes open to everyone".into()];
    };
    let mut open = routes_where(doc, |route| route["security"].is_null());
    open.extend(cells(group).map(|(route, _)| route.to_string()));
    let quoted = said.split('`').skip(1).step_by(2);
    let said: BTreeSet<String> = quoted
        .filter(|q| q.contains(" /"))
        .map(String::from)
        .collect();
    let missing = open
        .difference(&said)
        .map(|r| format!("{r}: the page does not say that it is open to everyone"));
    let extra = said.difference(&open).map(|r| {
        format!("{r}: the page calls it open to everyone, the API and the access table do not")
    });
    missing.chain(extra).collect()
}
