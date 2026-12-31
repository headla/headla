//! A schema of the OpenAPI document in words: what a value is (`list of text`, a link to a named shape), what it may be left at,
//! and a description as one line of Markdown.

use crate::compat::schema::resolve;
use serde_json::Value;

/// The name a `$ref` points at.
pub(super) fn named(schema: &Value) -> Option<&str> {
    schema["$ref"].as_str()?.rsplit('/').next()
}

/// Is it an envelope (`Data_User`, `List_User`, `Listed_Job`)? Such a shape is written out where it is used and gets no heading.
pub(super) fn is_envelope(name: &str) -> bool {
    name.contains('_')
}

/// What a value of the schema is, in words.
pub(super) fn words(doc: &Value, schema: &Value) -> String {
    if let Some(name) = named(schema) {
        return match name {
            "Problem" => "[Problem](api.md#errors)".into(),
            _ if is_envelope(name) => words(doc, resolve(doc, schema)),
            _ => format!("[{name}](#{})", name.to_lowercase()),
        };
    }
    if let Some(parts) = schema["allOf"].as_array() {
        return joined(parts.iter().map(|p| words(doc, p)), " and ");
    }
    if let Some(forms) = schema["oneOf"].as_array().or(schema["anyOf"].as_array()) {
        let forms: Vec<String> = forms.iter().map(|f| words(doc, f)).collect();
        let long = forms
            .iter()
            .any(|f| f.starts_with("list of ") || f.starts_with("object with "));
        return forms.join(if long { "; or " } else { " or " });
    }
    if let Some(values) = schema["enum"].as_array() {
        return format!("one of {}", joined(values.iter().map(code), ", "));
    }
    match &schema["type"] {
        Value::String(kind) => plain(doc, schema, kind),
        Value::Array(kinds) => {
            let kinds = kinds.iter().filter_map(Value::as_str);
            joined(kinds.map(|k| plain(doc, schema, k)), " or ")
        }
        _ => "any value".into(),
    }
}

fn joined(parts: impl Iterator<Item = String>, between: &str) -> String {
    parts.collect::<Vec<_>>().join(between)
}

/// A value of the document as code: a text without its quotes.
fn code(v: &Value) -> String {
    match v {
        Value::String(s) => format!("`{s}`"),
        other => format!("`{other}`"),
    }
}

/// One JSON type of a schema in words.
fn plain(doc: &Value, schema: &Value, kind: &str) -> String {
    match (kind, schema["format"].as_str().unwrap_or_default()) {
        ("string", "binary") => "file".into(),
        ("string", "date") => "text (a date)".into(),
        ("string", "date-time") => "text (a date and time)".into(),
        ("string", _) => "text".into(),
        ("integer", _) => "whole number".into(),
        ("boolean", _) => "`true` or `false`".into(),
        ("null", _) => "`null`".into(),
        ("array", _) => list(&words(doc, &schema["items"])),
        ("object", _) => object(doc, schema),
        (other, _) => other.into(),
    }
}

fn list(of: &str) -> String {
    if of.contains(" or ") {
        format!("list of ({of})")
    } else {
        format!("list of {of}")
    }
}

/// An object with the members it names, or a map with the kind of its values.
fn object(doc: &Value, schema: &Value) -> String {
    let members = schema["properties"].as_object().into_iter().flatten();
    let members: Vec<String> = members
        .map(|(name, s)| format!("`{name}` ({})", words(doc, s)))
        .collect();
    let others = &schema["additionalProperties"];
    if !members.is_empty() {
        format!("object with {}", members.join(", "))
    } else if others.as_object().is_some_and(|kind| !kind.is_empty()) {
        format!("object with any member ({})", words(doc, others))
    } else {
        "object".into()
    }
}

/// What a value means: its description, its default, its smallest and largest number and how many entries it needs.
pub(super) fn meaning(schema: &Value, description: &Value) -> String {
    let mut parts = vec![];
    let about = line(description.as_str().unwrap_or_default());
    if !about.is_empty() {
        let end = if about.ends_with(['.', '?', ':']) {
            ""
        } else {
            "."
        };
        parts.push(about + end);
    }
    let default = &schema["default"];
    if !default.is_null() && default != "" {
        parts.push(format!("Default: {}.", code(default)));
    }
    if !schema["minimum"].is_null() {
        parts.push(format!("At least {}.", schema["minimum"]));
    }
    if !schema["maximum"].is_null() {
        parts.push(format!("At most {}.", schema["maximum"]));
    }
    if !schema["minItems"].is_null() {
        parts.push(format!("At least {} entries.", schema["minItems"]));
    }
    parts.join(" ")
}

/// A description on one line, without the numbers of the issues it names and without the brackets of a link of the code.
pub(super) fn line(text: &str) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    without_issues(&one).replace("[`", "`").replace("`]", "`")
}

/// The same for the cell of a table, where a `|` would end it.
pub(super) fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// `text` without ` (issue #12)`, ` (#12)` and the `, issue #12` that ends a bracket; a number in a sentence stays.
fn without_issues(text: &str) -> String {
    let mut pieces = text.split('#');
    let mut out = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        let rest = piece.trim_start_matches(|c: char| c.is_ascii_digit());
        let before = out.strip_suffix("issue ").unwrap_or(&out).to_string();
        let numbered = rest.len() < piece.len();
        match rest.strip_prefix(')').filter(|_| numbered) {
            Some(after) if before.ends_with(" (") => {
                out = before.trim_end_matches(" (").to_string() + after;
            }
            Some(_) if before.ends_with(", ") => {
                out = before.trim_end_matches(", ").to_string() + rest;
            }
            _ => out = out + "#" + piece,
        }
    }
    out
}
