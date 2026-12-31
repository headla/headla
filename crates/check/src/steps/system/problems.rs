//! Issue #36: every error answer is an RFC 9457 problem. A 400, 401, 403, 404
//! and 409 are provoked and each body is checked member by member.

use crate::report::Report;
use crate::target::{Request, Response, Target};
use serde_json::{json, Value};

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("problems", 520)];

/// Words that would show the inside of the server.
const LEAKS: [&str; 6] = [
    "SELECT", "INSERT", "sqlx", "postgres", "panicked", "headla_",
];

/// One error to provoke: the request, and the status and code expected.
struct Case {
    request: Request,
    status: u16,
    code: &'static str,
}

fn case(request: Request, status: u16, code: &'static str) -> Case {
    Case {
        request,
        status,
        code,
    }
}

/// What is wrong with an answer, if anything.
fn shape(c: &Case, r: &Response) -> Option<String> {
    let path = c.request.path.split('?').next().unwrap_or("");
    let v = r.body.clone().unwrap_or(Value::Null);
    let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let slug = c.code.to_lowercase().replace('_', "-");
    let wrong = [
        (r.status != c.status, format!("status {}", r.status)),
        (
            r.content_type != "application/problem+json",
            format!("content type \"{}\"", r.content_type),
        ),
        (
            text("type") != format!("https://headla.com/problems/{slug}"),
            format!("type \"{}\"", text("type")),
        ),
        (text("title").is_empty(), "no title".into()),
        (text("detail").is_empty(), "no detail".into()),
        (
            text("instance") != path,
            format!("instance \"{}\"", text("instance")),
        ),
        (v["status"] != json!(c.status), "status member".into()),
        (text("code") != c.code, format!("code \"{}\"", text("code"))),
        (!v["errors"].is_array(), "no errors list".into()),
    ];
    let mut problems: Vec<String> = wrong
        .into_iter()
        .filter(|(bad, _)| *bad)
        .map(|(_, m)| m)
        .collect();
    problems.extend(
        LEAKS
            .iter()
            .filter(|w| r.text.contains(*w))
            .map(|w| format!("leaks \"{w}\"")),
    );
    (!problems.is_empty()).then(|| {
        format!(
            "{} {}: {}",
            c.request.method,
            c.request.path,
            problems.join(", ")
        )
    })
}

/// The five errors, each with the request that provokes it.
fn cases(admin: Option<&str>, editor: Option<&str>) -> Vec<Case> {
    let duplicate = json!({"title": "Again", "slug": "getting-started"});
    let wrong = json!({"email": "editor@example.com", "password": "wrong"});
    vec![
        case(
            Request::new("GET", "/items/articles?limit=abc").token(admin),
            400,
            "INVALID_QUERY_PARAMETER",
        ),
        case(
            Request::new("POST", "/auth/login").body(wrong),
            401,
            "INVALID_CREDENTIALS",
        ),
        case(
            Request::new("GET", "/users").token(editor),
            403,
            "PERMISSION_DENIED",
        ),
        case(
            Request::new("GET", "/no/such/route").token(admin),
            404,
            "UNKNOWN_ROUTE",
        ),
        case(
            Request::new("POST", "/items/articles")
                .token(admin)
                .body(duplicate),
            409,
            "DUPLICATE_VALUE",
        ),
    ]
}

/// A request again (the case keeps its own).
fn again(r: &Request) -> Request {
    Request {
        body: r.body.clone(),
        token: r.token.clone(),
        ..Request::new(r.method, &r.path)
    }
}

pub async fn check(t: &Target, r: &mut Report) {
    let (admin, editor) = t.admin_and_editor().await;
    let mut fails = vec![];
    for c in &cases(admin.as_deref(), editor.as_deref()) {
        let answer = t.call(again(&c.request)).await;
        fails.extend(shape(c, &answer));
    }
    // A field-level error names the field.
    let empty = Request::new("POST", "/items/articles")
        .token(admin.as_deref())
        .body(json!({"title": ""}));
    let named = t
        .call(empty)
        .await
        .body
        .map(|b| b["errors"][0]["field"].clone());
    if named != Some(json!("title")) {
        fails.push(format!(
            "an empty title was reported as {named:?}, not as the field \"title\""
        ));
    }
    r.record_fails("problems", &fails, "400 INVALID_QUERY_PARAMETER, 401 INVALID_CREDENTIALS, 403 PERMISSION_DENIED, 404 UNKNOWN_ROUTE and 409 DUPLICATE_VALUE all answer application/problem+json with type, title, status, detail, the request path as instance, code and errors, and nothing from inside the server; an invalid field is named in errors");
}
