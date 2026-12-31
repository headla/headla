//! The example of a route: a `curl` command made of its path, its token, and the query, body or form that
//! `crates/arch/api-examples/<part>.json` gives for it.

use super::route::Route;
use serde_json::Value;

/// The server of every example.
const SERVER: &str = "https://cms.example.com";
/// An example of an id that is a UUID.
const UUID: &str = "0193f1c2-7b1e-7c3a-9d52-5a1e6b0c4f77";
/// A body longer than this is written over several lines.
const ONE_LINE: usize = 90;

/// The command, with the note of the example before it.
pub(super) fn text(route: &Route, example: &Value) -> String {
    let note = example["note"].as_str();
    let note = note.map(|n| format!("{n}\n\n")).unwrap_or_default();
    format!("{note}```sh\n{}\n```\n", command(route, example))
}

fn command(route: &Route, example: &Value) -> String {
    let query = texts(&example["query"]);
    let mut first = String::from("curl");
    if !query.is_empty() {
        first.push_str(" -G");
    }
    if route.method != "get" {
        first.push_str(&format!(" -X {}", route.method.to_uppercase()));
    }
    let url = format!("{SERVER}{}", filled_path(route, example));
    let mut parts = vec![format!("{first} {url}")];
    if !route.op["security"].is_null() {
        parts.push("-H \"Authorization: Bearer $TOKEN\"".into());
    }
    parts.extend(
        query
            .iter()
            .map(|q| format!("--data-urlencode {}", quoted(q))),
    );
    parts.extend(
        texts(&example["form"])
            .iter()
            .map(|f| format!("-F {}", quoted(f))),
    );
    if let Some(body) = body(example) {
        parts.push("-H 'Content-Type: application/json'".into());
        parts.push(format!("-d {body}"));
    }
    if let Some(file) = example["save"].as_str() {
        parts.push(format!("-o {file}"));
    }
    parts.join(" \\\n  ")
}

/// The JSON of the body, or the file that holds it.
fn body(example: &Value) -> Option<String> {
    if let Some(file) = example["file"].as_str() {
        return Some(format!("@{file}"));
    }
    let body = example.get("body")?;
    let short = body.to_string();
    let long = serde_json::to_string_pretty(body).unwrap_or_default();
    Some(quoted(if short.len() > ONE_LINE {
        &long
    } else {
        &short
    }))
}

fn texts(list: &Value) -> Vec<&str> {
    let list = list.as_array().into_iter().flatten();
    list.filter_map(Value::as_str).collect()
}

/// A text as one word of the shell.
fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The path with a value for each parameter: the one the example gives, else one that fits the parameter's name and type. A
/// parameter with neither stays in its brackets.
pub(super) fn filled_path(route: &Route, example: &Value) -> String {
    let all = route.op["parameters"].as_array().into_iter().flatten();
    let mut path = route.path.to_string();
    for p in all.filter(|p| p["in"] == "path") {
        let name = p["name"].as_str().unwrap_or_default();
        let given = example["path"][name].as_str();
        if let Some(value) = given.or_else(|| usual(name, &p["schema"])) {
            path = path.replace(&format!("{{{name}}}"), value);
        }
    }
    path
}

/// The value a parameter of a path has in every example that gives none.
fn usual(name: &str, schema: &Value) -> Option<&'static str> {
    match name {
        "collection" => Some("articles"),
        "field" => Some("title"),
        "version" => Some("2"),
        "id" | "schedule" if schema["type"] == "integer" => Some("42"),
        "id" | "session" => Some(UUID),
        _ => None,
    }
}
