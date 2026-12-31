//! OpenAPI input rule (issue #562): the `#[utoipa::path]` of a handler describes what the handler reads. A handler that reads a
//! body (`JsonBody`, `OptionalJson`, `Multipart`) names `request_body`; one that reads the caller (`Auth`, `SetupAuth`) names
//! `security`; one that reads the items query (`ItemQuery`) names `ItemQueryParams`, or `SortParams` and `PageParams` when it
//! reads only `sort` and the paging fields (a handler that names all of `ItemQueryParams` but reads only those is found too);
//! one that reads `?preview` names `Preview`; one that reads the raw query string (`RawQuery`) names, inside its `params(...)`, a
//! query parameter beyond `ItemQueryParams`: a `("name" = T, Query)` entry or its own `…QueryParams` struct.
//! A handler that reads `OptionalJson` names its body as `Option<…>` (in `request_body = …` or `request_body(content = …)`),
//! and one that reads `JsonBody` or `Multipart` does not:
//! the document marks a body required exactly when the route refuses a request without it (issue #717).
//! A fuzzer and a client generator learn the input from the document only, so an input the annotation leaves out is never sent.

pub mod marks;

/// The text inside the `params(...)` of an annotation (empty when it has none), cut at the parenthesis that closes it.
fn params_of(note: &str) -> &str {
    inside(note, "params(")
}

/// The text after `open` (a name with its opening parenthesis) in an annotation, cut at the parenthesis that closes it; empty
/// when the annotation has no `open`.
fn inside<'a>(note: &'a str, open: &str) -> &'a str {
    let Some(start) = note.find(open).map(|at| at + open.len()) else {
        return "";
    };
    let mut depth = 1;
    for (i, c) in note[start..].char_indices() {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        if depth == 0 {
            return &note[start..start + i];
        }
    }
    &note[start..]
}

/// Does an annotation's `params(...)` name a query parameter of its own, beyond the items query: a `, Query)` entry or a
/// `…QueryParams` struct other than `ItemQueryParams`? A word in a description or elsewhere in the annotation does not count.
fn own_query(note: &str) -> bool {
    let params = params_of(note);
    let words = params.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'));
    let own_struct = words
        .map(|w| w.rsplit("::").next().unwrap_or(w))
        .any(|w| w.ends_with("QueryParams") && w != "ItemQueryParams");
    let tight = params.replace([' ', '\n'], "");
    own_struct || tight.contains(",Query)") || tight.contains(",Query,")
}

/// The type an annotation's `request_body` names: `T` in `request_body = T` and in `request_body(…, content = T, …)` (issue
/// #816), up to the comma or parenthesis that ends it outside `<…>`. `None` when it names no body type. Text inside quotes
/// (a description) does not count, and `content_type` is another key.
fn body_type(note: &str) -> Option<&str> {
    let at = note.find("request_body")? + "request_body".len();
    let rest = note[at..].trim_start();
    let value = match rest.strip_prefix('=') {
        Some(value) => value,
        None => {
            let args = inside(rest, "(");
            let key = args.match_indices("content").find_map(|(i, _)| {
                let after = args[i + "content".len()..].trim_start();
                let quoted = args[..i].matches('"').count() % 2 == 1;
                after.strip_prefix('=').filter(|_| !quoted)
            });
            key?
        }
    };
    let value = value.trim_start();
    let mut depth = 0;
    let end = value.char_indices().find(|&(_, c)| {
        depth += match c {
            '<' => 1,
            '>' => -1,
            _ => 0,
        };
        depth == 0 && (c == ',' || c == ')')
    });
    Some(value[..end.map_or(value.len(), |(i, _)| i)].trim())
}

/// Does the annotation name its body as `Option<…>`, the mark of a body that may be left out (issue #717)?
fn optional_body(note: &str) -> bool {
    body_type(note).is_some_and(|t| t.starts_with("Option<"))
}

/// One rule: (what the handler reads, what its annotation must then name, the check of the annotation).
type Rule = (&'static [&'static str], &'static str, fn(&str) -> bool);

const RULES: [Rule; 7] = [
    (
        &["JsonBody<", "OptionalJson<", "Multipart"],
        "request_body",
        |n| n.contains("request_body"),
    ),
    (
        &["OptionalJson<"],
        "request_body = Option<…> (the body may be left out)",
        |n| !n.contains("request_body") || optional_body(n),
    ),
    (
        &["JsonBody<", "Multipart"],
        "required request_body: the route refuses a request without a body",
        |n| !optional_body(n),
    ),
    (&["Auth(", "SetupAuth("], "security(", |n| {
        n.contains("security(")
    }),
    (&["ItemQuery("], "ItemQueryParams", |n| {
        n.contains("ItemQueryParams") || n.contains("SortParams") || n.contains("PageParams")
    }),
    (&["Query<Preview>"], "Preview", |n| n.contains("Preview")),
    (&["RawQuery("], "query parameter of its own", own_query),
];

/// One handler: (line of the annotation, annotation text, signature text up to the body, the body up to its closing brace).
type Handler<'a> = (usize, &'a str, &'a str, &'a str);

/// The handlers of one source text.
fn handlers(source: &str) -> Vec<Handler<'_>> {
    let mut out = vec![];
    let mut rest = source;
    let mut offset = 0;
    while let Some(at) = rest.find("#[utoipa::path(") {
        let after = &rest[at..];
        let sign_at = after.find("fn ").unwrap_or(after.len());
        let body_at = after[sign_at..]
            .find(") ->")
            .map_or(after.len(), |e| sign_at + e);
        let line = source[..offset + at].lines().count() + 1;
        let body = &after[body_at..];
        let end = [
            body.find("\n}").map(|e| e + 2),
            body.find("#[utoipa::path("),
        ]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(body.len());
        out.push((
            line,
            &after[..sign_at],
            &after[sign_at..body_at],
            &body[..end],
        ));
        offset += at + body_at.max(1);
        rest = &source[offset..];
    }
    out
}

/// Does a handler name all of `ItemQueryParams` while its body reads only `sort` and the paging fields of the items query it
/// binds (`ItemQuery(q)`)? Every use of `q` is then `q.sort`, `q.limit`, `q.offset`, `q.page` or `q.effective_offset`; a
/// handler that hands the whole query on (`&q`) may read any of it. Such a handler names `SortParams` and `PageParams`.
fn names_more_than_read(note: &str, signature: &str, body: &str) -> bool {
    const NARROW: [&str; 5] = ["sort", "limit", "offset", "page", "effective_offset"];
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let bound = signature
        .split("ItemQuery(")
        .nth(1)
        .and_then(|r| r.split(')').next());
    let Some(name) = bound.filter(|n| !n.is_empty() && note.contains("ItemQueryParams")) else {
        return false;
    };
    let fields: Vec<Option<&str>> = body
        .match_indices(name)
        .filter(|(at, _)| {
            let before = body[..*at].chars().next_back();
            let after = body[at + name.len()..].chars().next();
            !before.is_some_and(word) && !after.is_some_and(word)
        })
        .map(|(at, _)| {
            let rest = &body[at + name.len()..];
            rest.strip_prefix('.')
                .and_then(|r| r.split(|c| !word(c)).next())
        })
        .collect();
    // A body that does not use the query at all is left to the review: it may hand it on in a way this scan cannot see.
    !fields.is_empty()
        && fields
            .iter()
            .all(|f| f.is_some_and(|f| NARROW.contains(&f)))
}

/// Every handler of `sources` ((path, text)) whose annotation leaves out an input it reads, as `path:line: names no <part>`.
pub fn undescribed_inputs(sources: &[(String, String)]) -> Vec<String> {
    let mut out = vec![];
    for (path, text) in sources {
        for (line, note, signature, body) in handlers(text) {
            for (reads, names, named) in RULES {
                if reads.iter().any(|r| signature.contains(r)) && !named(note) {
                    out.push(format!("{path}:{line}: names no {names}"));
                }
            }
            if names_more_than_read(note, signature, body) {
                out.push(format!(
                    "{path}:{line}: names all of ItemQueryParams but reads only sort or paging"
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scan whose offset stops moving finds the first annotation again and again and never returns, so the whole test run
    /// would only time out. The scan therefore runs on its own thread, and the run ends with a failure when it does not
    /// return in 5 s; the exact (line, annotation, signature, body) list then catches an offset that moves to the wrong place. It
    /// is the only test of this binary that calls `handlers`, so no other test can hang first (issue #562; the same watchdog
    /// as `a_bounded_time_is_enough_to_read_every_kind_of_token` in `duplication/tokens_tests.rs`, issue #619).
    #[test]
    fn each_handler_is_cut_at_its_own_signature() {
        use std::sync::mpsc::{channel, RecvTimeoutError};
        let first = "#[utoipa::path(get)]\npub async fn a(Auth(c): Auth) -> R {}\n#[utoipa::path(post)]\nfn b(x: X) -> R {}\n";
        let later = "//! m\nuse x;\n#[utoipa::path(get)]\nfn c(y: Y) -> R {}\n\n#[utoipa::path(put)]\nfn d(z: Z) -> R {}\n";
        let (done, finished) = channel();
        std::thread::spawn(move || {
            done.send((handlers(first), handlers(later))).ok();
        });
        let (found, moved) = match finished.recv_timeout(std::time::Duration::from_secs(5)) {
            Ok(found) => found,
            Err(RecvTimeoutError::Disconnected) => panic!("the handler scan stopped with a panic"),
            Err(RecvTimeoutError::Timeout) => {
                eprintln!("the handler scan did not finish in 5 s: it loops forever");
                std::process::exit(101);
            }
        };
        assert_eq!(
            found,
            vec![
                (
                    1,
                    "#[utoipa::path(get)]\npub async ",
                    "fn a(Auth(c): Auth",
                    ") -> R {}\n"
                ),
                (3, "#[utoipa::path(post)]\n", "fn b(x: X", ") -> R {}\n"),
            ]
        );
        assert_eq!(
            moved,
            vec![
                (3, "#[utoipa::path(get)]\n", "fn c(y: Y", ") -> R {}\n\n"),
                (6, "#[utoipa::path(put)]\n", "fn d(z: Z", ") -> R {}\n"),
            ]
        );
    }

    #[test]
    fn the_params_are_cut_at_their_own_closing_parenthesis() {
        let note = "#[utoipa::path(get, params((\"w\" = u32, Query), JobQueryParams), responses((status = 200)))]";
        assert_eq!(params_of(note), "(\"w\" = u32, Query), JobQueryParams");
        assert_eq!(params_of("#[utoipa::path(get)]"), "");
        assert!(!own_query(
            "#[utoipa::path(get, params(ItemQueryParams), description = \"Query\")]"
        ));
        assert!(own_query(
            "#[utoipa::path(get, params((\"code\" = String, Query, description = \"x\")))]"
        ));
        // `_` and `:` stay inside one word; spaces, commas and parentheses split words.
        assert!(own_query(
            "#[utoipa::path(get, params(crate::jobs::JobQueryParams))]"
        ));
        assert!(own_query(
            "#[utoipa::path(get, params(Job_ItemQueryParams))]"
        ));
        assert!(!own_query(
            "#[utoipa::path(get, params(crate::http::ItemQueryParams))]"
        ));
        assert!(!own_query(
            "#[utoipa::path(get, params((\"id\" = u32, Path), ItemQueryParams))]"
        ));
    }

    // Closest test: `the_params_are_cut_at_their_own_closing_parenthesis`, which reads `params(...)`; this reads the type of
    // `request_body`, another part of the annotation with two forms of its own (issue #816).
    #[test]
    fn the_body_type_is_read_in_both_forms() {
        let note = "#[utoipa::path(post, request_body = Option<Vec<Login>>, tag = \"a\")]";
        assert_eq!(body_type(note), Some("Option<Vec<Login>>"));
        let note = "#[utoipa::path(post, request_body(description = \"content = Option<X>\", content_type = \"a\",\n    content = HashMap<String, u8>), tag = \"b\")]";
        assert_eq!(body_type(note), Some("HashMap<String, u8>"));
        assert_eq!(body_type("#[utoipa::path(get, tag = \"c\")]"), None);
        assert_eq!(
            body_type("#[utoipa::path(post, request_body(description = \"x\"))]"),
            None
        );
    }
}
