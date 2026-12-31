//! Model routes (issue #577): every handler of `crates/api/src` that answers with collections, fields or relations makes its answer from
//! the caller's model view (`SchemaService::model_view*`, which call `headla_access::model_view`), the answer functions take only what
//! that view gives (`SeenCollection`, `SeenField`), and no code of the API reads the raw model (`schema.find`).
//!
//! Issue #743: a function is read at any visibility and inside an `impl` block, a raw read is found when its chain is split over lines,
//! and a handler counts as viewed only when each statement that answers uses the view, not when `.model_view` is anywhere in it.

/// The functions that turn the model into an answer.
pub const ANSWERS: [&str; 7] = [
    "collection_json",
    "field_json",
    "relation_json",
    "collection_wire",
    "field_wire",
    "field_wire_in",
    "relation_wire",
];

/// What a handler calls to get the caller's model view.
const VIEW: &str = ".model_view";

/// The read of the whole model without a permission check: `.find(` on a chain that holds `schema`.
const RAW: &str = ".find(";

/// The functions of `text` before its test module, at any depth (inside `impl` blocks too), as (name, is a handler, body): a handler
/// is an `async fn` of any visibility. The body is the rest of the head line and the lines up to the next function, without comments.
fn functions(text: &str) -> Vec<(String, bool, String)> {
    let mut out: Vec<(String, bool, String)> = vec![];
    for line in text.lines() {
        if line.starts_with("#[cfg(test)]") {
            break;
        }
        let code = line.split("//").next().unwrap_or("").trim_start();
        match (head(code), out.last_mut()) {
            (Some((name, handler, rest)), _) => out.push((name, handler, format!("{rest}\n"))),
            (None, Some((_, _, body))) => {
                body.push_str(code);
                body.push('\n');
            }
            (None, None) => {}
        }
    }
    out
}

/// The name of the function whose head `code` is (`pub(crate) async fn name(`), whether it is `async`, and the rest of the line.
fn head(code: &str) -> Option<(String, bool, &str)> {
    let mut rest = code;
    if let Some(r) = rest.strip_prefix("pub") {
        let scoped = r.strip_prefix('(').and_then(|r| r.split_once(')'));
        rest = scoped.map_or(r, |(_, r)| r).trim_start();
    }
    let mut asynchronous = false;
    for word in ["const ", "async ", "unsafe "] {
        if let Some(r) = rest.strip_prefix(word) {
            asynchronous |= word == "async ";
            rest = r;
        }
    }
    let rest = rest.strip_prefix("fn ")?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    let after = &rest[name.len()..];
    (!name.is_empty()).then_some((name, asynchronous, after))
}

/// `body` on one line, without the spaces around a `.`, so a chain split over lines (`s\n.services\n.schema\n.find(`) reads as one.
fn compact(body: &str) -> String {
    body.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" .", ".")
        .replace(". ", ".")
}

/// Does `body` read the raw model: `.find(` on a chain of names that holds `schema`? A `.find(` on what a call gave
/// (`model_view(&acc).await?.into_iter().find(`) reads that, not the model.
fn reads_raw(body: &str) -> bool {
    let body = compact(body);
    body.match_indices(RAW).any(|(at, _)| {
        let link = |c: &char| c.is_alphanumeric() || matches!(c, '_' | '.' | '?' | '&' | '*');
        let chain: Vec<char> = body[..at].chars().rev().take_while(link).collect();
        let chain: String = chain.into_iter().rev().collect();
        chain
            .split(['.', '?', '&', '*'])
            .any(|name| name.contains("schema"))
    })
}

/// Is every answer of `body` made from the caller's model view? A statement that calls one of `answers` calls `.model_view` itself,
/// or uses a name bound by a statement that does (or by one that uses such a name).
fn answers_from_view(body: &str, answers: &[String]) -> bool {
    let mut viewed: Vec<String> = vec![];
    for statement in compact(body).split(';') {
        let from_view = statement.contains(VIEW) || calls(statement, &viewed);
        if from_view {
            viewed.extend(bound(statement));
        }
        if calls(statement, answers) && !from_view {
            return false;
        }
    }
    true
}

/// The names the last `let` of `statement` binds.
fn bound(statement: &str) -> Vec<String> {
    let Some((_, after)) = statement.rsplit_once("let ") else {
        return vec![];
    };
    let pattern = after.split('=').next().unwrap_or("");
    pattern
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty() && *w != "mut")
        .map(String::from)
        .collect()
}

/// Does `body` use one of `names`, called (`field_json(`) or passed on (`.map(collection_json)`)? A longer name that holds one
/// (`my_field_json`) does not count.
fn calls(body: &str, names: &[String]) -> bool {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    names.iter().any(|n| {
        body.match_indices(n.as_str()).any(|(at, _)| {
            let before = body[..at].chars().next_back();
            let after = body[at + n.len()..].chars().next();
            !before.is_some_and(ident) && !after.is_some_and(ident)
        })
    })
}

/// The handlers of the API in `sources` (path, text) that answer with model data, as `path::name`, each with whether it gets the
/// caller's model view. A handler answers with model data when it calls an answer function, or a function of its own file that does.
fn handlers(sources: &[(String, String)]) -> Vec<(String, bool)> {
    let mut out = vec![];
    for (path, text) in sources
        .iter()
        .filter(|(p, _)| p.starts_with("crates/api/src/"))
    {
        let fns = functions(text);
        let mut answers: Vec<String> = ANSWERS.iter().map(|a| a.to_string()).collect();
        let helpers: Vec<String> = fns
            .iter()
            .filter(|(name, handler, body)| {
                !handler && !ANSWERS.contains(&name.as_str()) && calls(body, &answers)
            })
            .map(|(name, _, _)| name.clone())
            .collect();
        answers.extend(helpers);
        for (name, handler, body) in &fns {
            if *handler && calls(body, &answers) {
                out.push((format!("{path}::{name}"), answers_from_view(body, &answers)));
            }
        }
    }
    out
}

/// The handlers that answer with model data, as `path::name`.
pub fn model_handlers(sources: &[(String, String)]) -> Vec<String> {
    handlers(sources).into_iter().map(|(h, _)| h).collect()
}

/// Every place that could answer with model data the caller may not see: a handler that does without the model view, an answer
/// function that takes something other than the view's types, and code of the API that reads the raw model.
pub fn unfiltered(sources: &[(String, String)]) -> Vec<String> {
    let mut out: Vec<String> = handlers(sources)
        .into_iter()
        .filter(|(_, viewed)| !viewed)
        .map(|(h, _)| format!("{h} answers with model data without the model view"))
        .collect();
    for (path, text) in sources
        .iter()
        .filter(|(p, _)| p.starts_with("crates/api/src/"))
    {
        for (name, _, body) in functions(text) {
            if reads_raw(&body) {
                out.push(format!("{path}::{name} reads the raw model"));
            }
        }
        for line in text.lines().filter(|l| l.starts_with("pub fn ")) {
            let named = ANSWERS
                .iter()
                .any(|a| line.starts_with(&format!("pub fn {a}(")));
            if named && !line.contains("Seen") {
                out.push(format!("{path}: {line} takes more than the model view"));
            }
        }
    }
    out
}
