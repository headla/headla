//! The shapes of a page: every named schema its routes use, directly or through another shape, with its members.

use super::words::{cell, is_envelope, line, meaning, named, words};
use serde_json::Value;
use std::collections::BTreeSet;

/// The headings of the errors, which the index describes once for every page.
const SHARED: [&str; 1] = ["Problem"];

fn schema<'a>(doc: &'a Value, name: &str) -> &'a Value {
    &doc["components"]["schemas"][name]
}

/// Add every name that `at` points at to `found`, and what those shapes point at.
fn collect(doc: &Value, at: &Value, found: &mut BTreeSet<String>) {
    if let Some(name) = named(at) {
        if !SHARED.contains(&name) && found.insert(name.to_string()) {
            collect(doc, schema(doc, name), found);
        }
    }
    match at {
        Value::Object(map) => map.values().for_each(|v| collect(doc, v, found)),
        Value::Array(list) => list.iter().for_each(|v| collect(doc, v, found)),
        _ => {}
    }
}

/// The sections of the shapes that the operations `ops` use, by name.
pub(super) fn sections<'a>(doc: &Value, ops: impl Iterator<Item = &'a Value>) -> String {
    let mut found = BTreeSet::new();
    ops.for_each(|op| collect(doc, op, &mut found));
    let shown = found.iter().filter(|name| !is_envelope(name));
    shown.map(|name| section(doc, name)).collect()
}

/// One shape: its description, and a table of its members or what it is in words.
pub(super) fn section(doc: &Value, name: &str) -> String {
    let shape = schema(doc, name);
    let mut out = format!("### {name}\n\n");
    let about = line(shape["description"].as_str().unwrap_or_default());
    if !about.is_empty() {
        out.push_str(&format!("{about}\n\n"));
    }
    let parts = shape["allOf"].as_array().into_iter().flatten();
    let (whole, own): (Vec<_>, Vec<_>) = parts.partition(|p| named(p).is_some());
    for part in whole {
        out.push_str(&format!("Every member of {}, and:\n\n", words(doc, part)));
    }
    let rows: String = std::iter::once(shape)
        .chain(own)
        .map(|part| rows(doc, part))
        .collect();
    if rows.is_empty() {
        out.push_str(&format!("It is: {}.\n\n", words(doc, shape)));
    } else {
        out.push_str(&format!(
            "| Member | Type | Required | Meaning |\n|---|---|---|---|\n{rows}\n"
        ));
    }
    out
}

/// The rows of the members an object names itself.
fn rows(doc: &Value, shape: &Value) -> String {
    let required = |name: &str| {
        let names = shape["required"].as_array().into_iter().flatten();
        names.into_iter().any(|r| r == name)
    };
    let members = shape["properties"].as_object().into_iter().flatten();
    members
        .map(|(name, s)| {
            format!(
                "| `{name}` | {} | {} | {} |\n",
                cell(&words(doc, s)),
                if required(name) { "yes" } else { "no" },
                cell(&meaning(s, &s["description"]))
            )
        })
        .collect()
}
