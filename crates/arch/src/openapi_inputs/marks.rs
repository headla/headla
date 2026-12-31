//! Body marks over the whole document (issue #816): the OpenAPI document marks a request body `required: true` on every route
//! whose handler reads `JsonBody` or `Multipart` (it refuses a request without a body), and `required: false` on every route
//! whose handler reads `OptionalJson`. The hook `crates/api/src/http/openapi/complete.rs` writes the second mark; this rule
//! reads every handler's route from its annotation and its mark from the document, so a mark that utoipa or the hook gets
//! wrong on any route is found, not only on the routes a golden test names.

use super::handlers;
use serde_json::Value;

/// What the document must say for a handler that reads one of these: (what it reads, the mark, the reason in words).
const READS: [(&[&str], bool, &str); 2] = [
    (&["JsonBody<", "Multipart"], true, "a body it needs"),
    (&["OptionalJson<"], false, "a body it may go without"),
];

/// The value of a `key = "…"` entry of an annotation; a key that only ends a longer word (`content_path`) does not count.
fn quoted<'a>(note: &'a str, key: &str) -> Option<&'a str> {
    note.match_indices(key).find_map(|(at, _)| {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let alone = !note[..at].chars().next_back().is_some_and(word);
        let value = note[at + key.len()..].trim_start().strip_prefix('=')?;
        let value = value.trim_start().strip_prefix('"')?;
        value.split('"').next().filter(|_| alone)
    })
}

/// The route an annotation describes: (`METHOD` in capitals, path). utoipa serves the operation at `context_path` + `path`.
fn route(note: &str) -> Option<(String, String)> {
    let args = note.strip_prefix("#[utoipa::path(")?.trim_start();
    let method = args.split([',', ' ', '\n', ')']).next()?;
    let context = quoted(note, "context_path").unwrap_or_default();
    Some((
        method.to_uppercase(),
        format!("{context}{}", quoted(note, "path")?),
    ))
}

/// Every handler of `sources` ((path, text)) whose body mark in `doc` is not the one its extractor needs, as
/// `file:line: METHOD /path reads …, so the document marks it required: …`.
pub fn wrong_marks(sources: &[(String, String)], doc: &Value) -> Vec<String> {
    let mut out = vec![];
    for (file, text) in sources {
        for (line, note, signature, _) in handlers(text) {
            for (reads, required, what) in READS {
                if !reads.iter().any(|r| signature.contains(r)) {
                    continue;
                }
                let Some((method, path)) = route(note) else {
                    out.push(format!(
                        "{file}:{line}: names no route, so its body mark cannot be read"
                    ));
                    continue;
                };
                let body = &doc["paths"][path.as_str()][method.to_lowercase()]["requestBody"];
                if body["required"] != Value::Bool(required) {
                    out.push(format!(
                        "{file}:{line}: {method} {path} reads {what}, so the document marks it required: {required}"
                    ));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_route_is_read_from_either_layout_of_the_annotation() {
        let one = "#[utoipa::path(delete, path = \"/users/{id}/2fa\", tag = \"users\")]\n";
        assert_eq!(
            route(one),
            Some(("DELETE".into(), "/users/{id}/2fa".into()))
        );
        let lines =
            "#[utoipa::path(\n    post,\n    context_path = \"/x\",\n    path=\"/files\")]\n";
        assert_eq!(route(lines), Some(("POST".into(), "/x/files".into())));
        assert_eq!(route("#[utoipa::path(get)]\n"), None);
    }

    // Closest test: `the_route_is_read_from_either_layout_of_the_annotation`, which reads the route alone; this checks that the
    // mark is looked up at the route utoipa serves (`context_path` + `path`), which needs a document and a handler.
    #[test]
    fn the_mark_is_read_at_the_context_path_and_the_path_joined() {
        let note =
            "#[utoipa::path(post, context_path = \"/x\", path = \"/files\", request_body = F)]\n";
        let sources = [(
            "c.rs".to_string(),
            format!("{note}fn c(form: Multipart) -> R {{}}\n"),
        )];
        let at = |path: &str| {
            let doc =
                serde_json::json!({"paths": {path: {"post": {"requestBody": {"required": true}}}}});
            wrong_marks(&sources, &doc)
        };
        assert_eq!(at("/x/files"), Vec::<String>::new());
        assert_eq!(
            at("/files"),
            ["c.rs:1: POST /x/files reads a body it needs, so the document marks it required: true"]
        );
    }
}
