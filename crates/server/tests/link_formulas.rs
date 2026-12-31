//! A field that links to another item never gets its value from a formula or a `set` rule (issue #1229): the API refuses one on a new
//! link and on a saved one, also on a link to a person who signs in (issue #1438), and a link that has one from before the rule keeps what the client sends.
//!
//! The closest test is `formulas_and_rules_are_enforced_by_the_server` in `calculated_fields.rs`: its collection has no link, and that
//! file is at its 300-line limit.

mod common;

use common::api::{as_admin, collections, error_fields, ok, person_in_new_role};
use common::{send, Services};
use headla_testkit::{with_env, Env};
use serde_json::{json, Value};

/// A link of `books` to `people` of the kind `kind`, with `extra` in its `meta`.
fn link(name: &str, kind: &str, extra: &Value) -> Value {
    let mut meta = json!({"kind": [kind]});
    for (key, value) in extra.as_object().into_iter().flatten() {
        meta[key] = value.clone();
    }
    json!({"field": name, "type": "integer", "meta": meta, "schema": {"foreign_key_table": "people"}})
}

/// `books`, with a number and two links to `people`, of whom there are three.
async fn library(s: &Services, admin: &str) {
    collections(s, admin, &[("people", "name"), ("books", "title")]).await;
    let pages = json!({"field": "pages", "type": "integer"});
    let plain = json!({});
    for field in [
        pages,
        link("author", "m2o", &plain),
        link("cover", "o2o", &plain),
    ] {
        ok(s, "POST", "/fields/books", admin, field).await;
    }
    for name in ["Ada", "Bo", "Cy"] {
        ok(s, "POST", "/items/people", admin, json!({"name": name})).await;
    }
}

/// The request is a 400 that names the field `field` and says why.
async fn refused(s: &Services, admin: &str, (method, uri): (&str, &str), body: Value, field: &str) {
    let answer = send(s, method, uri, Some(admin), body.clone()).await;
    assert_eq!(answer.status, 400, "{method} {body}: {:?}", answer.body);
    assert_eq!(error_fields(&answer.body), [field], "{:?}", answer.body);
    let said = answer.body["errors"][0]["message"].to_string();
    assert!(said.contains("the links to other items cannot"), "{said}");
}

#[tokio::test]
async fn a_formula_or_a_set_rule_on_a_link_is_refused_and_names_the_field() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        library(&s, &admin).await;
        let formula = json!({"formula": "pages"});
        let set = json!({"rules": [{"action": "set", "when": "true", "value": "1"}]});
        for gives in [formula, set] {
            for (kind, saved) in [("m2o", "author"), ("o2o", "cover")] {
                let new = link("reader", kind, &gives);
                refused(&s, &admin, ("POST", "/fields/books"), new, "reader").await;
                let uri = format!("/fields/books/{saved}");
                let change = json!({ "meta": gives });
                refused(&s, &admin, ("PATCH", &uri), change, saved).await;
            }
        }
        // A uuid that points at the people who sign in is a link as well (issue #1438): the formula would name any of them.
        let person = |name: &str, meta: &Value| json!({"field": name, "type": "uuid", "meta": meta, "schema": {"foreign_key_table": "users"}});
        let owner = person("owner", &json!({}));
        ok(&s, "POST", "/fields/books", &admin, owner).await;
        let formula = json!({"formula": "title"});
        let set = json!({"rules": [{"action": "set", "when": "true", "value": "title"}]});
        for gives in [formula, set] {
            let new = person("reader", &gives);
            refused(&s, &admin, ("POST", "/fields/books"), new, "reader").await;
            let change = json!({ "meta": gives });
            refused(&s, &admin, ("PATCH", "/fields/books/owner"), change, "owner").await;
        }
        let fields = ok(&s, "GET", "/fields/books", &admin, Value::Null).await;
        assert!(!fields.to_string().contains("reader"), "{fields}");
    })
    .await;
}

/// The links of `books` as a project made before the rule may hold them: `author` with a formula, `cover` with a `set` rule.
async fn links_with_values_of_their_own(env: &Env) {
    let older = "UPDATE headla_fields SET formula = CASE field WHEN 'author' THEN 'pages' END, rules = CASE field WHEN 'cover' \
                 THEN '[{\"action\": \"set\", \"when\": \"true\", \"value\": \"pages\"}]'::jsonb ELSE rules END \
                 WHERE collection = 'books' AND field IN ('author', 'cover')";
    let stored = sqlx::query(older).execute(&env.db.pool).await.unwrap();
    assert_eq!(stored.rows_affected(), 2);
    env.services.ctx.written().await;
}

#[tokio::test]
async fn a_link_saved_with_a_formula_or_a_set_rule_keeps_what_the_client_sends_and_can_be_repaired()
{
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        library(&s, &admin).await;
        links_with_values_of_their_own(&env).await;
        s.ctx.written().await;
        let links = async |id: &str| {
            let uri = format!("/items/books/{id}?fields=author,cover");
            ok(&s, "GET", &uri, &admin, Value::Null).await
        };
        let book = json!({"pages": 3, "author": 1, "cover": 2});
        ok(&s, "POST", "/items/books", &admin, book).await;
        assert_eq!(links("1").await, json!({"author": 1, "cover": 2}));
        let moved = json!({"pages": 1, "author": 2});
        ok(&s, "PATCH", "/items/books/1", &admin, moved).await;
        assert_eq!(links("1").await, json!({"author": 2, "cover": 2}));
        ok(&s, "POST", "/items/books", &admin, json!({"pages": 3})).await;
        assert_eq!(links("2").await, json!({"author": null, "cover": null}));

        // Two such links do not hold up each other's repair, nor another change of the collection.
        let year = json!({"field": "year", "type": "integer"});
        ok(&s, "POST", "/fields/books", &admin, year).await;
        let cleared = json!({"meta": {"formula": null}});
        let author = ok(&s, "PATCH", "/fields/books/author", &admin, cleared).await;
        assert!(author["meta"].get("formula").is_none(), "{author}");
        ok(&s, "DELETE", "/fields/books/year", &admin, Value::Null).await;
        let cleared = json!({"meta": {"rules": []}});
        ok(&s, "PATCH", "/fields/books/cover", &admin, cleared).await;
    })
    .await;
}

/// Closest test: `a_link_saved_with_a_formula_or_a_set_rule_keeps_what_the_client_sends_and_can_be_repaired`; its caller is the admin,
/// who sees what every link points at, and its links are relations.
#[tokio::test]
async fn whoever_may_not_see_the_people_gets_a_link_to_one_without_the_formula_it_was_saved_with() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        collections(&s, &admin, &[("books", "title")]).await;
        let owner = json!({"field": "owner", "type": "uuid", "schema": {"foreign_key_table": "users"}});
        ok(&s, "POST", "/fields/books", &admin, owner).await;
        let editor = person_in_new_role(&s, &admin, "Editor of books").await;
        let roles = ok(&s, "GET", "/roles", &admin, Value::Null).await;
        let role = roles.as_array().into_iter().flatten().find(|r| r["name"] == "Editor of books");
        let grant = json!({"role": role.unwrap()["id"], "collection": "books", "privilege": "select", "effect": "allow"});
        ok(&s, "POST", "/permissions", &admin, grant).await;
        let older = "UPDATE headla_fields SET formula = 'title', rules = '[{\"action\": \"set\", \"when\": \"true\", \"value\": \"title\"}, \
                     {\"action\": \"required\", \"when\": \"true\"}]'::jsonb WHERE collection = 'books' AND field = 'owner'";
        let stored = sqlx::query(older).execute(&env.db.pool).await.unwrap();
        assert_eq!(stored.rows_affected(), 1);
        env.services.ctx.written().await;
        s.ctx.written().await;
        let seen = async |who: &str| {
            let field = ok(&s, "GET", "/fields/books/owner", who, Value::Null).await;
            let rules = field["meta"]["rules"].as_array().cloned().unwrap_or_default();
            let actions: Vec<Value> = rules.iter().map(|r| r["action"].clone()).collect();
            let table = field["schema"]["foreign_key_table"].clone();
            (table, field["meta"]["formula"].clone(), json!(actions))
        };
        assert_eq!(seen(&admin).await, (json!("users"), json!("title"), json!(["set", "required"])));
        assert_eq!(seen(&editor).await, (Value::Null, Value::Null, json!(["required"])));
    })
    .await;
}
