//! OpenAPI input rule over the real tree (issue #562): every handler's `#[utoipa::path]` names the body, the token and the query
//! parameters it reads. The rule is shown on planted text too.
//!
//! Closest tests: `limiter_calls.rs`, which scans the same Rust sources for another rule; its function and planted text are of
//! the limiter, so this rule gets its own file.

use headla_arch::openapi_inputs::marks::wrong_marks;
use headla_arch::openapi_inputs::undescribed_inputs;
use headla_arch::source_scan::{root, rust_sources};
use serde_json::{json, Value};

#[test]
fn every_handler_describes_what_it_reads() {
    let api: Vec<(String, String)> = rust_sources()
        .into_iter()
        .filter(|(p, _)| p.starts_with("crates/api/src/"))
        .collect();
    let annotated = api
        .iter()
        .filter(|(_, t)| t.contains("#[utoipa::path("))
        .count();
    assert!(annotated >= 20, "only {annotated} files with handlers");
    assert_eq!(undescribed_inputs(&api), Vec::<String>::new());
    // The golden file equals the generated document (`crates/api/tests/openapi_golden.rs`), so its marks are the ones served.
    let golden = std::fs::read_to_string(root().join("crates/api/tests/openapi.golden.json"));
    let doc: Value = serde_json::from_str(&golden.unwrap_or_default()).unwrap_or(Value::Null);
    assert!(doc["paths"].as_object().is_some_and(|p| p.len() >= 20));
    assert_eq!(wrong_marks(&api, &doc), Vec::<String>::new());
}

#[test]
fn a_planted_handler_that_hides_its_input_is_found() {
    let good = "#[utoipa::path(post, request_body = Login, security((\"bearer\" = []), ()), params(ItemQueryParams))]\n\
                pub async fn a(Auth(c): Auth, ItemQuery(q): ItemQuery, JsonBody(b): JsonBody<Login>) -> R {}\n\
                #[utoipa::path(delete, request_body = Option<ProofBody>)]\nfn j(OptionalJson(b): OptionalJson<ProofBody>) -> R {}\n\
                #[utoipa::path(get, params(ItemQueryParams, JobQueryParams))]\nfn e(ItemQuery(q): ItemQuery, RawQuery(p): RawQuery) -> R {}\n\
                #[utoipa::path(get, params((\"width\" = Option<u32>, Query)))]\nfn f(RawQuery(p): RawQuery) -> R {}\n\
                #[utoipa::path(get, params(crate::http::openapi::SortParams))]\nfn h(ItemQuery(q): ItemQuery) -> R {}\n\
                #[utoipa::path(get, params(ItemQueryParams))]\nfn k(ItemQuery(q): ItemQuery) -> R {\n    let seq = q.sort.len();\n    items.list(&q, seq)\n}\n\
                #[utoipa::path(get, params(PageParams, SortParams))]\nfn l(ItemQuery(q): ItemQuery) -> R {\n    (q.limit, q.sort)\n}\n";
    let bad = "#[utoipa::path(post, responses((status = 200)))]\n\
               pub async fn b(SetupAuth(c): SetupAuth, ItemQuery(q): ItemQuery, OptionalJson(b): OptionalJson<P>) -> R {}\n\
               #[utoipa::path(patch)]\nfn c(Query(p): Query<Preview>, form: Multipart) -> R {}\n\
               #[utoipa::path(get, params(ItemQueryParams))]\nfn d(ItemQuery(q): ItemQuery, RawQuery(p): RawQuery) -> R {}\n\
               #[utoipa::path(get, responses((status = 200, description = \"Query answer\")))]\nfn g(RawQuery(p): RawQuery) -> R {}\n\
               #[utoipa::path(get, params(ItemQueryParams))]\nfn m(ItemQuery(query): ItemQuery) -> R {\n    roles.list(&query.sort)\n}\n\
               #[utoipa::path(get, params(ItemQueryParams))]\nfn n(ItemQuery(q): ItemQuery) -> R {\n    (q.limit, q.effective_offset())\n}\n\
               #[utoipa::path(get, params(ItemQueryParams))]\nfn o(ItemQuery(q): ItemQuery) -> R {\n    (q.sort, aq.filter)\n}\n\
               #[utoipa::path(get, params(ItemQueryParams))]\nfn p(ItemQuery(q): ItemQuery) -> R {\n    (q.sort, q2.filter)\n}\n\
               #[utoipa::path(delete, request_body = ProofBody)]\nfn q(OptionalJson(b): OptionalJson<ProofBody>) -> R {}\n\
               #[utoipa::path(post, request_body = Option<Login>)]\nfn r(JsonBody(b): JsonBody<Login>) -> R {}\n";
    // `q` reads a body it may go without, `r` one it needs: the document marks each body required exactly when the route refuses
    // a request without it (issue #717).
    // `o` and `p` read only `q.sort`: `aq` and `q2` hold `q` with a word character on one side only, so they are other names
    // and their `filter` does not count as a read of the items query.
    let sources = [
        ("crates/api/src/a.rs".to_string(), good.to_string()),
        ("crates/api/src/b.rs".to_string(), bad.to_string()),
    ];
    assert_eq!(
        undescribed_inputs(&sources),
        vec![
            "crates/api/src/b.rs:1: names no request_body",
            "crates/api/src/b.rs:1: names no security(",
            "crates/api/src/b.rs:1: names no ItemQueryParams",
            "crates/api/src/b.rs:3: names no request_body",
            "crates/api/src/b.rs:3: names no Preview",
            "crates/api/src/b.rs:5: names no query parameter of its own",
            "crates/api/src/b.rs:7: names no query parameter of its own",
            "crates/api/src/b.rs:9: names all of ItemQueryParams but reads only sort or paging",
            "crates/api/src/b.rs:13: names all of ItemQueryParams but reads only sort or paging",
            "crates/api/src/b.rs:17: names all of ItemQueryParams but reads only sort or paging",
            "crates/api/src/b.rs:21: names all of ItemQueryParams but reads only sort or paging",
            "crates/api/src/b.rs:25: names no request_body = Option<…> (the body may be left out)",
            "crates/api/src/b.rs:27: names no required request_body: the route refuses a request without a body",
        ]
    );
}

// Closest test: `a_planted_handler_that_hides_its_input_is_found`, which plants the `request_body = …` form; this plants the
// `request_body(content = …)` form, and adding it there takes that test over the 50-line function rule.
#[test]
fn the_body_type_form_is_checked_against_the_handler() {
    // `s`, `t` and `u` name the body type in the `request_body(content = …)` form: the rule reads that type too, and not a
    // word in the description (issue #816).
    let text = "#[utoipa::path(delete, request_body(content = Option<ProofBody>, description = \"The proof\"))]\nfn s(OptionalJson(b): OptionalJson<ProofBody>) -> R {}\n\
                #[utoipa::path(post, request_body(content = Option<Login>, content_type = \"application/json\"))]\nfn t(JsonBody(b): JsonBody<Login>) -> R {}\n\
                #[utoipa::path(delete, request_body(content = ProofBody, description = \"Option<ProofBody> is not named\"))]\nfn u(OptionalJson(b): OptionalJson<ProofBody>) -> R {}\n";
    let sources = [("crates/api/src/s.rs".to_string(), text.to_string())];
    assert_eq!(
        undescribed_inputs(&sources),
        vec![
            "crates/api/src/s.rs:3: names no required request_body: the route refuses a request without a body",
            "crates/api/src/s.rs:5: names no request_body = Option<…> (the body may be left out)",
        ]
    );
}

// Closest test: `a_planted_handler_that_hides_its_input_is_found`, which checks annotations against handlers; this checks the
// document's mark of each body against the handler, and takes a document that test does not have.
#[test]
fn a_body_mark_that_disagrees_with_the_handler_is_found() {
    let text = "#[utoipa::path(post, path = \"/login\", request_body = Login)]\nfn a(JsonBody(b): JsonBody<Login>) -> R {}\n\
                #[utoipa::path(delete, path = \"/sessions/{id}\", request_body = Option<P>)]\nfn b(OptionalJson(b): OptionalJson<P>) -> R {}\n\
                #[utoipa::path(\n    post,\n    path = \"/files\",\n    request_body(content = F, content_type = \"multipart/form-data\"))]\n\
                fn c(form: Result<Multipart, E>) -> R {}\n";
    let sources = [("crates/api/src/c.rs".to_string(), text.to_string())];
    let marked = |login: Value, sessions: Value, files: Value| {
        let doc = json!({"paths": {"/login": {"post": {"requestBody": login}},
            "/sessions/{id}": {"delete": {"requestBody": sessions}}, "/files": {"post": {"requestBody": files}}}});
        wrong_marks(&sources, &doc)
    };
    let (needed, optional) = (json!({"required": true}), json!({"required": false}));
    assert_eq!(
        marked(needed.clone(), optional.clone(), needed.clone()),
        Vec::<String>::new()
    );
    assert_eq!(
        marked(optional.clone(), needed.clone(), json!({})),
        [
            "crates/api/src/c.rs:1: POST /login reads a body it needs, so the document marks it required: true",
            "crates/api/src/c.rs:3: DELETE /sessions/{id} reads a body it may go without, so the document marks it required: false",
            "crates/api/src/c.rs:5: POST /files reads a body it needs, so the document marks it required: true",
        ]
    );
    // A route the document does not hold, or holds without a body, is a fault too: the mark cannot be read.
    let empty = wrong_marks(&sources, &json!({"paths": {}}));
    assert_eq!(empty.len(), 3, "{empty:?}");
}
