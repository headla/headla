//! The writes `system_answers.rs` checks: what they need made first (checked as well), and the calls themselves, each made and previewed
//! where a route answers either a new thing or its SQL (`CollectionOrSql`, `FieldOrSql`, `IndexOrSql`, `RelationOrSql`),
//! both branches of a sign-in start (`SignedInOrSent`), and a change of one's own roles (`ChangedUser` with `session`).

use super::{fitted, Call};
use headla_testkit::provider_server::FakeProvider;
use headla_testkit::ADMIN_PW;
use serde_json::{json, Value};

/// A collection with two text fields, which the field, index and relation writes change.
const CHECKS: &str = "answer_checks";

/// A row policy of the new role, which `writes` changes.
fn policy(name: &str) -> Value {
    json!({"role": "author", "collection": "articles", "privilege": "select", "name": name,
        "using": {"status": {"_eq": "published"}}})
}

/// Make a role, an access policy, a webhook and a row policy, and turn the provider `google` on against `idp`; each answer is checked
/// against `doc` too. Returns the ids of what was made, by the route's name (`roles`, `access-policies`, `webhooks`, `policies`), and the
/// misfits of the answers.
pub async fn made(
    app: &axum::Router,
    admin: &str,
    doc: &Value,
    idp: &FakeProvider,
) -> (Value, Vec<String>) {
    let google = json!({"enabled": true, "client_id": "client-1", "client_secret": "secret-1", "issuer": idp.base()});
    let hook = json!({"name": "Rebuild", "url": "https://example.com/hook",
        "collections": ["articles"], "events": ["created"]});
    let new = [
        plain("POST", "/roles", json!({"name": "Answer checkers"})),
        plain("POST", "/access-policies", json!({"name": "Answer checks"})),
        plain("POST", "/webhooks", hook),
        plain("POST", "/policies", policy("Published articles")),
        (
            "PUT",
            "/auth/providers/{id}",
            "/auth/providers/google".into(),
            google,
        ),
    ];
    let (mut ids, mut wrong) = (json!({}), vec![]);
    for c in &new {
        let (v, misfit) = fitted(app, admin, doc, c).await;
        ids[c.1.trim_start_matches('/')] = v["data"]["id"].clone();
        wrong.extend(misfit);
    }
    (ids, wrong)
}

/// A call whose path in the document is the one sent.
fn plain(method: &'static str, path: &'static str, body: Value) -> Call {
    (method, path, path.to_string(), body)
}

/// A call sent once with `?preview=true` (the SQL) and once without (the new thing).
fn both(path: &'static str, uri: &str, body: &Value) -> [Call; 2] {
    [
        ("POST", path, format!("{uri}?preview=true"), body.clone()),
        ("POST", path, uri.to_string(), body.clone()),
    ]
}

/// The changes of the model: a collection, a field, an index, a relation and its conversion, each previewed and made.
fn model_writes() -> Vec<Call> {
    let fields = json!([{"field": "text", "type": "string"}, {"field": "note", "type": "string"}]);
    let relation =
        json!({"kind": "m2o", "collection": CHECKS, "related": "articles", "field": "article"});
    let steps = [
        both(
            "/collections",
            "/collections",
            &json!({"collection": CHECKS, "fields": fields}),
        ),
        both(
            "/fields/{collection}",
            &format!("/fields/{CHECKS}"),
            &json!({"field": "extra", "type": "string"}),
        ),
        both(
            "/indexes/{collection}",
            &format!("/indexes/{CHECKS}"),
            &json!({"fields": ["text", "note"]}),
        ),
        both("/relations", "/relations", &relation),
        both(
            "/relations/convert",
            "/relations/convert",
            &json!({"collection": CHECKS, "field": "article"}),
        ),
    ];
    steps.into_iter().flatten().collect()
}

/// Every write checked, in the order it is sent; `ids` are what `made` made.
pub fn writes(ids: &Value) -> Vec<Call> {
    let role = ids["roles"].clone();
    let login = json!({"email": "admin@example.com", "password": ADMIN_PW});
    let mut out = vec![
        plain(
            "POST",
            "/permissions",
            json!({"role": role, "collection": "articles", "privilege": "select"}),
        ),
        plain("POST", "/tokens", json!({"name": "Checker", "role": role})),
        (
            "PATCH",
            "/policies/{id}",
            format!("/policies/{}", ids["policies"]),
            policy("Only published articles"),
        ),
        (
            "PATCH",
            "/access-policies/{id}",
            format!(
                "/access-policies/{}",
                ids["access-policies"].as_str().unwrap_or("")
            ),
            json!({"description": "Checks answers"}),
        ),
        (
            "PUT",
            "/roles/{id}/access-policies/{policy}",
            format!(
                "/roles/{}/access-policies/{}",
                role.as_str().unwrap_or(""),
                ids["access-policies"].as_str().unwrap_or("")
            ),
            Value::Null,
        ),
        plain("PATCH", "/settings", json!({"project_name": "Answers"})),
        plain("POST", "/auth/2fa/setup", Value::Null),
        plain("POST", "/auth/login", login.clone()),
        (
            "POST",
            "/auth/{method}/start",
            "/auth/password/start".into(),
            login,
        ),
        (
            "POST",
            "/auth/{method}/start",
            "/auth/google/start".into(),
            json!({}),
        ),
    ];
    out.extend(model_writes());
    out
}

/// The last call, since it signs the administrator out everywhere: they give themselves one more role, so the answer
/// carries `session`, the new tokens of this session.
pub fn own_roles(me: &Value, role: &Value) -> Call {
    let mut roles = me["roles"].as_array().cloned().unwrap_or_default();
    roles.push(role.clone());
    let id = me["id"].as_str().unwrap_or_default();
    (
        "PATCH",
        "/users/{id}",
        format!("/users/{id}"),
        json!({"roles": roles}),
    )
}
