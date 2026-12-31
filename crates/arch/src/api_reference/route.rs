//! The routes of the OpenAPI document, and the section of one route: its parameters, its body, its answers, its errors and an
//! example of a request.

use super::example;
use super::words::{cell, line, meaning, words};
use serde_json::Value;

/// The methods the reference knows, in the order it lists them.
pub(super) const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

/// One route of the document.
#[derive(Debug, Clone, Copy)]
pub(super) struct Route<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub op: &'a Value,
}

impl Route<'_> {
    /// `GET /items/{collection}`: the route's heading and the name of its example.
    pub fn key(&self) -> String {
        format!("{} {}", self.method.to_uppercase(), self.path)
    }

    /// The anchor of the heading on the page: lower case, a space as `-`, and no other punctuation than `-` and `_`.
    pub fn anchor(&self) -> String {
        let kept = |c: &char| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ');
        let key = self.key().to_lowercase();
        key.chars()
            .filter(kept)
            .collect::<String>()
            .replace(' ', "-")
    }
}

/// Every route of the document, by path and then by method.
pub(super) fn routes(doc: &Value) -> Vec<Route<'_>> {
    let paths = doc["paths"].as_object().into_iter().flatten();
    let mut all: Vec<Route> = paths
        .flat_map(|(path, item)| {
            let there = METHODS
                .iter()
                .filter_map(move |m| Some((*m, item.get(*m)?)));
            there.map(move |(method, op)| Route { method, path, op })
        })
        .collect();
    all.sort_by_key(|r| r.path);
    all
}

/// The section of one route.
pub(super) fn section(doc: &Value, route: &Route, example: &Value) -> String {
    let op = route.op;
    let mut out = format!("### `{}`\n\n", route.key());
    if op["deprecated"] == true {
        out.push_str("**Deprecated**: it goes away in a later major version.\n\n");
    }
    if op["security"].is_null() {
        out.push_str("Needs no token.\n\n");
    }
    out.push_str(&parameters(doc, op));
    out.push_str(&body(doc, &op["requestBody"]));
    let (errors, answers): (Vec<_>, Vec<_>) = op["responses"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(status, _)| *status != "default")
        .partition(|(status, _)| status.starts_with(['4', '5']));
    out.push_str("**Answers**\n\n");
    for (status, answer) in answers {
        let text = line(answer["description"].as_str().unwrap_or_default());
        out.push_str(&format!("* `{status}`: {text}{}\n", content(doc, answer)));
    }
    if !errors.is_empty() {
        out.push_str("\n**Errors**\n\n");
    }
    for (status, answer) in errors {
        let text = line(answer["description"].as_str().unwrap_or_default());
        out.push_str(&format!("* `{status}`: {text}\n"));
    }
    out.push_str(&format!(
        "\n**Example**\n\n{}\n",
        example::text(route, example)
    ));
    out
}

/// The table of the parameters of the path and the query.
fn parameters(doc: &Value, op: &Value) -> String {
    let Some(all) = op["parameters"].as_array().filter(|a| !a.is_empty()) else {
        return String::new();
    };
    let mut out = String::from(
        "**Parameters**\n\n| Name | In | Type | Required | Meaning |\n|---|---|---|---|---|\n",
    );
    for p in all {
        out.push_str(&format!(
            "| `{}` | {} | {} | {} | {} |\n",
            p["name"].as_str().unwrap_or_default(),
            p["in"].as_str().unwrap_or_default(),
            cell(&words(doc, &p["schema"])),
            if p["required"] == true { "yes" } else { "no" },
            cell(&meaning(&p["schema"], &p["description"])),
        ));
    }
    out.push('\n');
    out
}

/// The line that says what the body of the request is.
fn body(doc: &Value, body: &Value) -> String {
    let Some((media, form)) = body["content"].as_object().and_then(|c| c.iter().next()) else {
        return String::new();
    };
    let need = if body["required"] == true {
        ""
    } else {
        ", may be left out"
    };
    let about = body["description"].as_str().unwrap_or_default();
    let about = if about.is_empty() {
        String::new()
    } else {
        format!(". {}", line(about))
    };
    let form = words(doc, &form["schema"]);
    format!("**Body** (`{media}`{need}): {form}{about}\n\n")
}

/// What an answer holds: the shape of its JSON, or the media types of the bytes; nothing for an answer without a body.
fn content(doc: &Value, answer: &Value) -> String {
    let Some(media) = answer["content"].as_object() else {
        return String::new();
    };
    match media.get("application/json") {
        Some(json) => format!(". Holds: {}", words(doc, &json["schema"])),
        None => {
            let types: Vec<String> = media.keys().map(|m| format!("`{m}`")).collect();
            format!(". Holds the bytes: {}", types.join(", "))
        }
    }
}
