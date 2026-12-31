//! What the upgrade test and the release baseline share (issue #241): the project of a release (the demo, and a collection for
//! every field type and every kind of relation, with items), the requests whose answers are kept, and a catalogue of a schema.

use super::common::api::{collections, ok};
use super::{send, Services};
use headla_core::DemoPasswords;
use serde_json::{json, Value};

/// The password of the three demo logins of the fixture of a release (the self-test is run with it as `HEADLA_DEMO_PASSWORD`).
pub const PASSWORD: &str = "fixture-key-alpha-7391";

pub fn demo_logins() -> DemoPasswords {
    DemoPasswords([PASSWORD.into(), PASSWORD.into(), PASSWORD.into()])
}

/// The collections the fixture adds to the demo and the field types and kinds of relation they hold.
pub const FIXTURE_TYPES: [&str; 8] = [
    "string", "text", "integer", "float", "boolean", "dateTime", "uuid", "json",
];
pub const FIXTURE_KINDS: [&str; 5] = ["m2o", "o2m", "m2m", "o2o", "o2o-inverse"];

/// A collection with a field of every type, and an item.
async fn make_types(s: &Services, admin: &str) {
    let fields: Vec<Value> = [
        ("text_s", "string"),
        ("text_l", "text"),
        ("int_n", "integer"),
        ("float_n", "float"),
        ("flag", "boolean"),
        ("moment", "dateTime"),
        ("ident", "uuid"),
        ("doc", "json"),
    ]
    .iter()
    .map(|(f, t)| json!({"field": f, "type": t}))
    .collect();
    ok(
        s,
        "POST",
        "/collections",
        admin,
        json!({"collection": "fx_types", "meta": {"id_type": "number"}, "fields": fields}),
    )
    .await;
    let row = json!({"text_s": "short", "text_l": "a longer text", "int_n": 3, "float_n": "19.99", "flag": true,
        "moment": "2026-11-26T09:30:00Z", "ident": "6f0c3b1e-6f0e-4c53-9b1e-2f9d3a7f0c11", "doc": {"a": [1, 2]}});
    ok(s, "POST", "/items/fx_types", admin, row).await;
}

/// A pair of collections for each kind of relation, linked, with items.
async fn make_relations(s: &Services, admin: &str) {
    collections(
        s,
        admin,
        &[
            ("fx_orders", "number"),
            ("fx_invoices", "label"),
            ("fx_authors", "name"),
            ("fx_books", "title"),
        ],
    )
    .await;
    collections(
        s,
        admin,
        &[
            ("fx_posts", "title"),
            ("fx_tags", "name"),
            ("fx_members", "name"),
            ("fx_profiles", "bio"),
        ],
    )
    .await;
    let relations = [
        json!({"kind": "m2o", "collection": "fx_invoices", "related": "fx_orders", "field": "order"}),
        json!({"kind": "o2m", "collection": "fx_authors", "related": "fx_books", "field": "author", "alias": "books"}),
        json!({"kind": "m2m", "collection": "fx_posts", "related": "fx_tags", "alias": "tags", "junction_id_type": "number"}),
        json!({"kind": "o2o", "collection": "fx_profiles", "related": "fx_members", "field": "member", "alias": "profile", "on_delete": "CASCADE"}),
    ];
    for body in relations {
        ok(s, "POST", "/relations", admin, body).await;
    }
    fill_relations(s, admin).await;
}

/// Items that are linked to each other, one for each kind of relation.
async fn fill_relations(s: &Services, admin: &str) {
    let order = ok(
        s,
        "POST",
        "/items/fx_orders",
        admin,
        json!({"number": "A-1"}),
    )
    .await["id"]
        .clone();
    ok(
        s,
        "POST",
        "/items/fx_invoices",
        admin,
        json!({"label": "first", "order": order}),
    )
    .await;
    ok(
        s,
        "POST",
        "/items/fx_authors",
        admin,
        json!({"name": "Ada", "books": [{"title": "Notes"}]}),
    )
    .await;
    ok(
        s,
        "POST",
        "/items/fx_posts",
        admin,
        json!({"title": "Hello", "tags": [{"name": "news"}]}),
    )
    .await;
    ok(
        s,
        "POST",
        "/items/fx_members",
        admin,
        json!({"name": "Bo", "profile": {"bio": "about Bo"}}),
    )
    .await;
}

/// A revision, a draft and a scheduled change of article 1, which an upgrade must keep reachable by the item (issue #286).
async fn make_history(s: &Services, admin: &str) {
    let item = "/items/articles/1";
    ok(s, "PATCH", item, admin, json!({"title": "Kept revision"})).await;
    let draft = format!("{item}/draft");
    ok(s, "PATCH", &draft, admin, json!({"title": "Kept draft"})).await;
    let when = json!({"run_at": "2030-06-01T09:00:00Z", "action": "change", "changes": {"status": "archived"}});
    ok(s, "POST", &format!("{item}/schedules"), admin, when).await;
}

/// Add to the demo project a collection for every field type and one for each kind of relation, with items, and the history of an
/// article.
pub async fn make_fixture(s: &Services, admin: &str) {
    make_types(s, admin).await;
    make_relations(s, admin).await;
    make_history(s, admin).await;
}

/// The requests whose answers are kept: every route without a parameter that an administrator may read, and the answers about the
/// collections of the fixture.
pub fn requests() -> Vec<String> {
    let mut list: Vec<String> = [
        "/",
        "/server/ping",
        "/server/health",
        "/server/info",
        "/setup",
        "/settings",
        "/collections",
        "/fields",
        "/relations",
        "/roles",
        "/permissions",
        "/policies",
        "/users",
        "/users/me",
        "/users/me/preferences",
        "/tokens",
        "/jobs",
        "/jobs/stats",
        "/auth/methods",
        "/auth/providers",
        "/auth/sessions",
        "/auth/identities",
        "/model/export",
        "/items/articles?limit=3",
        "/items/articles?limit=3&fields=*,author.*",
        "/items/authors?limit=3",
        "/collections/articles",
        "/fields/articles",
        "/roles/editor",
    ]
    .iter()
    .map(|u| u.to_string())
    .collect();
    for c in [
        "fx_types",
        "fx_orders",
        "fx_invoices",
        "fx_authors",
        "fx_books",
        "fx_posts",
        "fx_tags",
        "fx_members",
        "fx_profiles",
    ] {
        list.push(format!("/items/{c}?limit=3"));
        list.push(format!("/collections/{c}"));
        list.push(format!("/fields/{c}"));
    }
    for (c, deep) in [
        ("fx_invoices", "*,order.*"),
        ("fx_authors", "*,books.*"),
        ("fx_posts", "*,tags.*"),
        ("fx_members", "*,profile.*"),
    ] {
        list.push(format!("/items/{c}?fields={deep}"));
    }
    list
}

/// The shape of what the API answers to each of [`requests`], keyed by `GET <uri>`. A request that is not answered with 200 is an error.
pub async fn record(s: &Services, admin: &str) -> Result<Value, String> {
    let mut out = serde_json::Map::new();
    for uri in requests() {
        let a = send(s, "GET", &uri, Some(admin), Value::Null).await;
        if a.status != 200 {
            return Err(format!("GET {uri} answers {} {:?}", a.status, a.body));
        }
        out.insert(
            format!("GET {uri}"),
            super::compat::shapes::shape_of(&a.body),
        );
    }
    Ok(Value::Object(out))
}

/// The answers of [`record`] when they are `wanted`. Otherwise nothing is asked, so no answer can fail the caller.
pub async fn answers_if(wanted: bool, s: &Services, admin: &str) -> Result<Option<Value>, String> {
    if !wanted {
        return Ok(None);
    }
    record(s, admin).await.map(Some)
}
