//! What the OpenAPI document says a route takes matches what its handler reads (issue #562): a body the handler parses into a
//! known shape has that shape in the document, a route reads only the query parameters it lists, and a free-form body is kept
//! for the routes whose input is a project's own fields.
//!
//! Closest test: `openapi_golden.rs` (`the_document_describes_the_public_routes` and the checks after it). That file is near
//! the 300-line limit and holds the whole-document checks; these check single operations against their handlers.

use headla_api::ApiDoc;
use headla_core::items::revisions::check_schedule;
use headla_core::Query;
use serde_json::{json, Value};
use utoipa::OpenApi;

fn doc() -> Value {
    serde_json::to_value(ApiDoc::openapi()).unwrap_or_default()
}

/// The JSON schema of an operation's request body, with a `$ref` to a component resolved.
fn body_schema(doc: &Value, method: &str, path: &str) -> Value {
    let schema =
        &doc["paths"][path][method]["requestBody"]["content"]["application/json"]["schema"];
    match schema["$ref"].as_str().and_then(|r| r.rsplit('/').next()) {
        Some(name) => doc["components"]["schemas"][name].clone(),
        None => schema.clone(),
    }
}

/// The routes whose body is a project's own fields (an item, a user, a role, the settings), or a sign-in method's own form:
/// any object is what the handler reads, so the document cannot say more.
const FREE_FORM: [&str; 14] = [
    "PATCH /settings",
    "PATCH /roles/{id}",
    "POST /policies",
    "PATCH /policies/{id}",
    "POST /auth/{method}/start",
    "POST /auth/{method}/callback",
    "POST /auth/{method}/enrol",
    "PATCH /users/me",
    "PATCH /users/{id}",
    "PATCH /users/me/preferences",
    "PATCH /files/{id}",
    "PATCH /files/{id}/draft",
    "PATCH /items/{collection}/{id}",
    "PATCH /items/{collection}/{id}/draft",
];

/// Every `METHOD /path` whose JSON body is any object with no properties named.
fn free_form_bodies(doc: &Value) -> Vec<String> {
    let mut out = vec![];
    for (path, item) in doc["paths"].as_object().into_iter().flatten() {
        for (method, _) in item.as_object().into_iter().flatten() {
            let schema = body_schema(doc, method, path);
            let bare = schema["type"] == "object" && schema.get("properties").is_none();
            if bare && schema.get("required").is_none() {
                out.push(format!("{} {path}", method.to_uppercase()));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn a_free_form_body_is_only_where_the_input_is_a_projects_own_fields() {
    let mut allowed: Vec<String> = FREE_FORM.iter().map(|s| s.to_string()).collect();
    allowed.sort();
    assert_eq!(free_form_bodies(&doc()), allowed);
}

#[test]
fn the_bodies_with_a_known_shape_name_their_required_members() {
    let doc = doc();
    let list_of_text = json!({"type": "array", "items": {"type": "string"}});
    let order = body_schema(&doc, "put", "/fields/{collection}");
    assert_eq!(order["required"], json!(["fields"]), "{order}");
    assert_eq!(order["properties"]["fields"], list_of_text);
    let index = body_schema(&doc, "post", "/indexes/{collection}");
    assert_eq!(index["required"], json!(["fields"]), "{index}");
    assert_eq!(index["properties"]["fields"]["minItems"], 2);
    for path in [
        "/collections/{collection}/rename",
        "/fields/{collection}/{field}/rename",
    ] {
        let rename = body_schema(&doc, "post", path);
        assert_eq!(rename["required"], json!(["to"]), "{path}: {rename}");
        assert_eq!(rename["properties"]["alias_days"]["maximum"], 365);
    }
    let schedule = body_schema(&doc, "post", "/items/{collection}/{id}/schedules");
    assert_eq!(schedule["required"], json!(["run_at", "action"]));
    let run_at = &schedule["properties"]["run_at"];
    assert_eq!(
        (&run_at["type"], &run_at["format"], &run_at["pattern"]),
        (
            &json!("string"),
            &json!("date-time"),
            &json!(r"(Z|\+00:00)$")
        )
    );
    schedule_actions_are_the_handlers(&schedule["properties"]["action"]["enum"]);
}

/// The actions the document lists for a schedule (`listed`) are the ones the check of the handler takes (issue #1242).
fn schedule_actions_are_the_handlers(listed: &Value) {
    assert_eq!(listed, &json!(["publish", "change"]));
    let refused = |action: &Value| {
        let changes = (action == "change").then(|| json!({"title": "x"}));
        let body = json!({"run_at": "2027-06-01T09:00:00Z", "action": action, "changes": changes});
        let new = serde_json::from_value(body).expect("the body is a schedule");
        check_schedule(&new, 1_800_000_000).is_err()
    };
    let words = listed.as_array().into_iter().flatten();
    assert_eq!(words.filter(|w| refused(w)).count(), 0, "{listed}");
    assert!(refused(&json!("explode")));
}

#[test]
fn a_route_lists_only_the_query_parameters_it_reads() {
    let doc = doc();
    let paging = ["limit", "offset", "page"];
    // (route, the query parameters its handler reads, in the order of the document).
    let exported = ["format", "fields", "filter", "search", "locale", "sort"];
    let routes: [(&str, Vec<&str>); 9] = [
        ("/users", [&["sort"], &paging[..]].concat()),
        // Issue #525: an export reads what to export and its order, never a page or a count.
        ("/export/{collection}", exported.to_vec()),
        ("/files/export", exported.to_vec()),
        ("/roles", [&["sort"], &paging[..]].concat()),
        ("/items/{collection}/{id}/revisions", paging.to_vec()),
        ("/files/{id}/revisions", paging.to_vec()),
        ("/jobs", [&paging[..], &["state", "name"]].concat()),
        (
            "/activity",
            [
                &paging[..],
                &["sort", "collection", "item", "action"],
                &["user", "from", "to", "zone", "role"],
            ]
            .concat(),
        ),
        (
            "/files",
            vec![
                "fields",
                "filter",
                "search",
                "locale",
                "sort",
                "limit",
                "offset",
                "page",
                "count",
                "aggregate",
                "after",
            ],
        ),
    ];
    for (path, reads) in routes {
        let names: Vec<&str> = doc["paths"][path]["get"]["parameters"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["in"] == "query")
            .filter_map(|p| p["name"].as_str())
            .collect();
        assert_eq!(names, reads, "{path}");
    }
}

/// The query parameters called `name`, each with the path of its route.
fn parameters_called(doc: &Value, name: &str) -> Vec<(String, Value)> {
    let mut out = vec![];
    for (path, ops) in doc["paths"].as_object().into_iter().flatten() {
        for (_, op) in ops.as_object().into_iter().flatten() {
            let all = op["parameters"].as_array().into_iter().flatten();
            let named = all.filter(|p| p["name"] == name && p["in"] == "query");
            out.extend(named.map(|p| (path.clone(), p.clone())));
        }
    }
    out
}

// Its own test, not part of `a_route_lists_only_the_query_parameters_it_reads`: that test checks a fixed list of routes, while
// this one finds every route that pages and checks how its `page` and `limit` parameters are described.
// Issue #756: `page=0` is read as page 1, as the server always did, so every route that pages allows it (`minimum: 0`) and
// says so; the items list is one of them. Issue #1242: the reader takes a `limit` of -1 and refuses anything below.
#[test]
fn every_route_that_pages_describes_the_page_and_the_limit_as_they_are_read() {
    let doc = doc();
    let pages = parameters_called(&doc, "page");
    let limits = parameters_called(&doc, "limit");
    for listed in ["/items/{collection}", "/jobs"] {
        assert!(pages.iter().any(|(path, _)| path == listed), "{pages:?}");
    }
    for (path, page) in pages {
        assert_eq!(page["schema"]["minimum"], 0, "{path}: {page}");
        let says = page["description"].as_str().unwrap_or_default();
        assert!(
            says.contains("pages count from 1; 0 is read as 1"),
            "{path}: {page}"
        );
        // Issue #1633: a list without a usual page says that its `page` needs a `limit`; the items have one, so theirs does not.
        let needs = says.contains("a `page` without a `limit` is a 400");
        match path.as_str() {
            "/users" | "/roles" => assert!(needs, "{path}: {says}"),
            "/items/{collection}" => assert!(!needs, "{path}: {says}"),
            _ => {}
        }
        let limit = limits.iter().find(|(at, _)| *at == path).map(|(_, l)| l);
        let least = limit.and_then(|l| l["schema"]["minimum"].as_i64());
        assert_eq!(least, Some(-1), "{path}: {limit:?}");
    }
    let read = |limit: &str| Query::parse(&[("limit".to_string(), limit.to_string())]);
    assert!(read("-1").is_ok() && read("-2").is_err());
}

// Closest test: `ping_answers_json`, which names the media type of one answer; this checks the schema of each media type of two.
#[test]
fn the_bytes_of_a_file_are_binary_in_every_type_they_are_sent_as() {
    let answers = &doc()["paths"]["/assets/{id}"]["get"]["responses"];
    let mut sent: Vec<&str> = headla_core::files::served_types().collect();
    sent.sort_unstable();
    for status in ["200", "206"] {
        let content = answers[status]["content"].as_object();
        let mut media: Vec<&str> = content.into_iter().flatten().map(|(m, _)| &**m).collect();
        media.sort_unstable();
        assert_eq!(media, sent, "{status}");
        for (_, one) in content.into_iter().flatten() {
            let binary = json!({"type": "string", "format": "binary"});
            assert_eq!(one["schema"], binary, "{status}");
        }
    }
    assert!(sent.contains(&"image/webp") && sent.contains(&"application/octet-stream"));
}

#[test]
fn ping_answers_json() {
    let ping = &doc()["paths"]["/server/ping"]["get"]["responses"]["200"]["content"];
    let media: Vec<&String> = ping
        .as_object()
        .into_iter()
        .flatten()
        .map(|(m, _)| m)
        .collect();
    assert_eq!(media, vec!["application/json"]);
}

/// Every `(method, path)` that an `#[utoipa::path]` in `text` describes.
fn annotated(text: &str) -> Vec<(String, String)> {
    let notes = text.split("#[utoipa::path(").skip(1);
    let pairs = notes.filter_map(|n| {
        let (method, rest) = n.split_once(',')?;
        let path = rest.split_once("path = \"")?.1.split_once('"')?.0;
        Some((method.trim().to_string(), path.to_string()))
    });
    pairs.collect()
}

/// The Rust files under `dir`, read.
fn sources(dir: &std::path::Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .flat_map(|e| match e.path() {
            p if p.is_dir() => sources(&p),
            p if p.extension().is_some_and(|x| x == "rs") => {
                std::fs::read_to_string(p).into_iter().collect()
            }
            _ => vec![],
        })
        .collect()
}

#[test]
fn every_annotated_handler_is_in_the_document() {
    let doc = doc();
    let src = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("src");
    let all: Vec<(String, String)> = sources(&src).iter().flat_map(|t| annotated(t)).collect();
    assert!(all.len() >= 120, "only {} annotated handlers", all.len());
    let missing: Vec<String> = all
        .iter()
        .filter(|(m, p)| doc["paths"][p.as_str()][m.as_str()].is_null())
        .map(|(m, p)| format!("{} {p}", m.to_uppercase()))
        .collect();
    assert_eq!(missing, Vec::<String>::new());
    assert_eq!(
        annotated("#[utoipa::path(put, path = \"/a/{b}\", tag = \"x\")]"),
        vec![("put".to_string(), "/a/{b}".to_string())]
    );
}

#[test]
fn a_planted_free_form_body_is_found_and_a_typed_one_is_not() {
    let body = |schema: Value| json!({"requestBody": {"content": {"application/json": {"schema": schema}}}});
    let planted = json!({"paths": {
        "/a": {"post": body(json!({"type": "object"}))},
        "/b": {"put": body(json!({"type": "object", "required": ["to"], "properties": {"to": {"type": "string"}}}))},
    }});
    assert_eq!(free_form_bodies(&planted), vec!["POST /a"]);
}
