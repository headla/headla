//! The table of deprecated routes against the OpenAPI document (issue #670).
//!
//! A route is deprecated by one row of the table `DEPRECATED` in [`TABLE`]; the document marks the same operations
//! `deprecated`. The compatibility gate reads the table as text (this crate cannot depend on the API crate) and refuses a
//! document whose marked routes differ from the rows, in either direction.

use super::openapi::METHODS;
use serde_json::Value;

/// The source file that holds the table `DEPRECATED`, from the root of the repository.
pub const TABLE: &str = "crates/api/src/http/deprecated.rs";

const START: &str = "pub const DEPRECATED: &[Deprecation] = &[";

/// The quoted value of `field: "…"` in a row of the table.
fn field<'a>(row: &'a str, name: &str) -> Option<&'a str> {
    let after = row.split_once(&format!("{name}: \""))?.1;
    after.split_once('"').map(|(value, _)| value)
}

/// The rows of the table, split into the ones the gate can compare and the ones it cannot read.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Rows {
    /// Each readable row as `METHOD /path`, sorted.
    pub read: Vec<String>,
    /// Each row whose `method` or `path` is not a plain string literal, as its source text on one line.
    pub unreadable: Vec<String>,
}

/// The rows of the table in `source`; `None` when the table is not there.
pub fn table(source: &str) -> Option<Rows> {
    let body = source.split_once(START)?.1.split_once("];")?.0;
    let mut rows = Rows::default();
    for row in body.split("Deprecation {").skip(1) {
        match (field(row, "method"), field(row, "path")) {
            (Some(method), Some(path)) => rows.read.push(format!("{method} {path}")),
            _ => rows.unreadable.push(one_line(row)),
        }
    }
    rows.read.sort();
    Some(rows)
}

/// `row` without its closing brace, with its whitespace folded to single spaces.
fn one_line(row: &str) -> String {
    let text = row.split_whitespace().collect::<Vec<_>>().join(" ");
    text.trim_end_matches(',')
        .trim_end_matches('}')
        .trim()
        .to_string()
}

/// Every operation `doc` marks `deprecated`, as `METHOD /path`, sorted.
pub fn marked(doc: &Value) -> Vec<String> {
    let mut out = vec![];
    let paths = doc.get("paths").and_then(Value::as_object);
    for (path, item) in paths.into_iter().flatten() {
        for method in METHODS {
            let op = item.get(method);
            if op.and_then(|o| o.get("deprecated")) == Some(&Value::Bool(true)) {
                out.push(format!("{} {path}", method.to_uppercase()));
            }
        }
    }
    out.sort();
    out
}

/// What keeps the table in `source` and the document `doc` apart: a row the document does not mark, a marked route
/// without a row, or a table that cannot be read.
pub fn disagreements(doc: &Value, source: &str) -> Vec<String> {
    let Some(Rows {
        read: rows,
        unreadable,
    }) = table(source)
    else {
        return vec![format!("the table DEPRECATED was not found in {TABLE}")];
    };
    let unread = unreadable.iter().map(|r| {
        format!("a row of the table DEPRECATED cannot be read (its method and path must be plain string literals): {r}")
    });
    let marks = marked(doc);
    let missing = rows.iter().filter(|r| !marks.contains(r)).map(|r| {
        format!(
            "{r} is in the table DEPRECATED but the OpenAPI document does not mark it deprecated"
        )
    });
    let extra = marks.iter().filter(|m| !rows.contains(m)).map(|m| {
        format!("{m} is marked deprecated in the OpenAPI document but has no row in the table DEPRECATED")
    });
    unread.chain(missing).chain(extra).collect()
}
