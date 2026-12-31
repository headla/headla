//! What the requests of the matrix name, made by the administrator for one request: content, files, the model, roles, people, tokens,
//! webhooks and jobs. Its names are the `<name>`s of `access_matrix.table`.

use super::callers::signed;
use super::{text, Cell, PASSWORD};
use crate::common::uploads::{green_picture, upload};
use crate::common::{access_token, send};
use headla_core::queue_name;
use headla_testkit::AUTHOR_PW;
use serde_json::{json, Value};

/// The thing called `name`, or None when no maker knows it.
pub async fn make(cell: &mut Cell<'_>, name: &str) -> Option<String> {
    if let Some(value) = content(cell, name).await {
        return Some(value);
    }
    if let Some(value) = model(cell, name).await {
        return Some(value);
    }
    if let Some(value) = access(cell, name).await {
        return Some(value);
    }
    people(cell, name).await
}

/// Articles are the demo author's (the first of the demo's authors is that person) and published, so everyone may read them.
async fn content(cell: &mut Cell<'_>, name: &str) -> Option<String> {
    Some(match name {
        "n" => cell.n.to_string(),
        "soon" => "2030-06-01T09:00:00Z".into(),
        "article" => article(cell).await,
        "drafted" => {
            let id = article(cell).await;
            drafted(cell, &format!("/items/articles/{id}")).await;
            id
        }
        "schedule" => scheduled(cell, &format!("/items/articles/{}", cell.made["article"])).await,
        "drafted-file" => {
            let id = file(cell).await;
            drafted(cell, &format!("/files/{id}")).await;
            id
        }
        "draft-version" => draft_version(cell).await,
        "file-schedule" => scheduled(cell, &format!("/files/{}", cell.made["file"])).await,
        "file" => file(cell).await,
        _ => return None,
    })
}

/// Give the thing at the address `of` a draft.
async fn drafted(cell: &Cell<'_>, of: &str) {
    let (at, later) = (format!("{of}/draft"), json!({"title": "Later"}));
    let saved = send(&cell.kit.s, "PATCH", &at, Some(&cell.kit.admin), later).await;
    assert_eq!(saved.status, 200, "{}", saved.body);
}

/// The version of the draft that was made last, which is the one of this request.
pub async fn draft_version(cell: &Cell<'_>) -> String {
    let drafted = ["drafted", "drafted-file"].map(|name| cell.made.get(name));
    let item = drafted.into_iter().flatten().next();
    let sql = "SELECT max(version)::text FROM headla_drafts WHERE item_key = $1";
    let item = item.expect("the line names what has the draft first");
    cell.kit.read(sql, item).await
}

/// A change of the thing at the address `of`, set for later.
async fn scheduled(cell: &Cell<'_>, of: &str) -> String {
    let change = json!({"run_at": "2030-06-01T09:00:00Z", "action": "change", "changes": {"title": "Later"}});
    cell.kit.made(&format!("{of}/schedules"), change).await
}

/// A picture the demo author uploaded.
async fn file(cell: &Cell<'_>) -> String {
    let s = &cell.kit.s;
    let author = access_token(s, "author@example.com", AUTHOR_PW).await;
    let sent = upload(s, &author, "matrix.png", &green_picture()).await;
    assert_eq!(sent.status, 200);
    text(&sent.json()["data"]["id"])
}

async fn article(cell: &Cell<'_>) -> String {
    let slug = format!("matrix-{}", cell.n);
    let body = json!({"title": "Matrix", "slug": slug, "status": "published", "author": 1});
    cell.kit.made("/items/articles", body).await
}

async fn model(cell: &mut Cell<'_>, name: &str) -> Option<String> {
    let kit = cell.kit;
    Some(match name {
        "collection" => collection(cell).await,
        "linking" => {
            let from = collection(cell).await;
            let link =
                json!({"kind": "m2o", "collection": from, "related": "articles", "field": "link"});
            kit.answer("/relations", link).await;
            from
        }
        "index" => {
            let at = format!("/indexes/{}", cell.made["collection"]);
            text(
                &kit.answer(&at, json!({"fields": ["first", "second"]}))
                    .await["name"],
            )
        }
        "order" => {
            let all = send(&kit.s, "GET", "/collections", Some(&kit.admin), Value::Null).await;
            let all = all.body["data"].as_array().cloned().unwrap_or_default();
            let places = all.iter().map(|c| json!({"collection": c["collection"]}));
            Value::from(places.collect::<Vec<_>>()).to_string()
        }
        _ => return None,
    })
}

async fn collection(cell: &Cell<'_>) -> String {
    let name = format!("matrix_{}", cell.n);
    let fields =
        json!([{"field": "first", "type": "string"}, {"field": "second", "type": "string"}]);
    let body = json!({"collection": name, "fields": fields});
    cell.kit.answer("/collections", body).await;
    name
}

/// Roles and what they hold, API tokens, webhooks and jobs.
async fn access(cell: &mut Cell<'_>, name: &str) -> Option<String> {
    let (kit, n) = (cell.kit, cell.n);
    let role = || kit.made("/roles", json!({"name": format!("Matrix {n}")}));
    Some(match name {
        "role" => role().await,
        "policy" => {
            // Roles and policies share their names, and a line can ask for one of each.
            let body = json!({"name": format!("Matrix policy {n}")});
            kit.made("/access-policies", body).await
        }
        "grant" => {
            let body = json!({"role": role().await, "collection": "articles", "privilege": "select", "effect": "allow"});
            kit.made("/permissions", body).await
        }
        "rule" => {
            let body = json!({"role": role().await, "collection": "articles", "privilege": "select", "name": "drafts",
                "using": {"status": {"_eq": "draft"}}});
            kit.made("/policies", body).await
        }
        "token" => {
            let body = json!({"name": format!("Matrix {n}"), "role": "author"});
            kit.made("/tokens", body).await
        }
        "webhook" => {
            let body = json!({"name": "Matrix", "url": "https://hooks.example.com/matrix", "collections": ["articles"],
                "events": ["created"]});
            kit.made("/webhooks", body).await
        }
        "failed-job" => job(cell, "Failed").await,
        "waiting-job" => job(cell, "Pending").await,
        _ => return None,
    })
}

/// A job in a state the queue library would leave it in. The queue table is shared by every project, so the id carries this test's schema.
async fn job(cell: &Cell<'_>, status: &str) -> String {
    let schema = &cell.kit.env.schema;
    let id = format!("{schema}-matrix-{}", cell.n);
    let envelope = json!({"name": "demo.send", "version": 1, "payload": {"to": id}});
    let sql = "INSERT INTO apalis.jobs (id, job_type, job, status, attempts, max_attempts, last_result, done_at)
         VALUES ($1, $2, convert_to($3, 'UTF8'), $4, 3, 3, $5, CASE WHEN $4 = 'Failed' THEN now() END)";
    let row = sqlx::query(sql)
        .bind(&id)
        .bind(queue_name(Some(schema)))
        .bind(envelope.to_string())
        .bind(status)
        .bind(json!({"Err": "the matrix's job failed"}));
    row.execute(&cell.kit.env.db.pool).await.unwrap();
    id
}

/// Somebody else, without a role: as they are, with two-factor sign-in on, locked, or invited and not here yet.
async fn people(cell: &mut Cell<'_>, name: &str) -> Option<String> {
    let kit = cell.kit;
    let email = format!("person-{}@example.com", cell.n);
    Some(match name {
        "person" => kit.person(&email, None).await,
        "session" => {
            signed(kit, &email, PASSWORD).await;
            let sql = "SELECT id FROM headla_sessions WHERE user_id = $1";
            kit.read(sql, &cell.made["person"]).await
        }
        "guarded" => {
            let id = kit.person(&email, None).await;
            let sql = "UPDATE headla_users SET totp_enabled = true WHERE id = $1 AND email = $2";
            kit.run(sql, &id, &email).await;
            id
        }
        "locked" => {
            let id = kit.person(&email, None).await;
            let sql = "UPDATE headla_users SET locked_until = now() + interval '1 hour' WHERE id = $1 AND email = $2";
            kit.run(sql, &id, &email).await;
            id
        }
        "invited" => kit.made("/users/invite", json!({"email": email})).await,
        _ => return None,
    })
}
