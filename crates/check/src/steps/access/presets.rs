//! A preset set through the API fills in an item that a member creates (issue #1310): the admin makes a role that may read the articles
//! and add one with a title only, with a preset for the status; a new person with that role creates an article without a status, and reads it
//! back with the value of the preset and not the default "draft". A preset for a field that does not exist is refused and changes nothing.
//! Everything made is removed at the end, and what a killed run left is removed first.
//!
//! The closest step is `access` (`columns.rs`), which limits the demo author; it cannot be extended, because a preset on the demo role
//! would fill in the articles of the other proofs, and a role and a person of its own need a clean-up that `access` does not have.

use crate::clean::{self, Names};
use crate::target::{Request, Target};
use serde_json::{json, Value};

// The step of this file: it carries its own `run`, so no list names it.
crate::steps::auto_step!("presets", 574, |c, r| {
    let began = std::time::Instant::now();
    let fails = match c.target.admin().await {
        Some(admin) => clean::around(c.target, &admin, NAMES, prove(c.target, &admin)).await,
        None => vec!["could not sign in as the administrator".into()],
    };
    let detail = if fails.is_empty() { PASSED.into() } else { fails.join("; ") };
    r.record_timed("presets", fails.is_empty(), detail, began.elapsed());
});

const PASSED: &str = "a grant to add articles was saved through the API with the preset status = archived, and the list of grants shows it; a member who may write only the title created an article and read it back archived; a preset for an unknown field was refused with 400 and left the grant as it was";
const ROLE: &str = "Preset writers";
const EMAIL: &str = "preset-writer@example.com";
const PASSWORD: &str = "a writer with presets 1310";
const NAMES: Names<'static> = Names {
    users: &[EMAIL],
    roles: &[ROLE],
    ..Names::NONE
};

/// One call that has to answer 200; the data of its answer.
async fn call(t: &Target, token: &str, (method, path): (&'static str, &str), body: Value) -> Result<Value, String> {
    let r = t.call(Request::new(method, path).token(Some(token)).body(body)).await;
    match r.status {
        200 => Ok(r.data().clone()),
        status => Err(format!("{method} {path}: {status} {}", r.text)),
    }
}

/// What is wrong; empty when the preset filled in the article of the member.
async fn prove(t: &Target, admin: &str) -> Vec<String> {
    match run(t, admin).await {
        Ok(fails) => fails,
        Err(e) => vec![e],
    }
}

async fn run(t: &Target, admin: &str) -> Result<Vec<String>, String> {
    let mut fails = vec![];
    let role = call(t, admin, ("POST", "/roles"), json!({"name": ROLE})).await?["id"].clone();
    let grant = |privilege: &str, columns: Value, presets: Value| json!({"role": role, "collection": "articles", "privilege": privilege, "columns": columns, "presets": presets});
    call(t, admin, ("POST", "/permissions"), grant("select", Value::Null, Value::Null)).await?;
    let presets = json!({"status": "archived"});
    let saved = call(t, admin, ("POST", "/permissions"), grant("insert", json!(["title"]), presets.clone())).await?;
    let wrong = grant("insert", json!(["title"]), json!({"no_such_field": 1}));
    let refused = t.call(Request::new("POST", "/permissions").token(Some(admin)).body(wrong)).await;
    if refused.status != 400 {
        fails.push(format!("a preset for an unknown field answered {}", refused.status));
    }
    let id = role.as_str().unwrap_or_default();
    let listed = call(t, admin, ("GET", &format!("/permissions?role={id}")), Value::Null).await?;
    let shown = listed.as_array().is_some_and(|all| all.contains(&saved));
    if saved["presets"] != presets || !shown {
        fails.push(format!("the grant was saved as {saved} and the list shows {listed}"));
    }
    let person = json!({"email": EMAIL, "password": PASSWORD, "roles": [role]});
    call(t, admin, ("POST", "/users"), person).await?;
    fails.extend(member(t, admin).await.err());
    Ok(fails)
}

/// The member creates an article with a title only and reads it back; the admin removes it.
async fn member(t: &Target, admin: &str) -> Result<(), String> {
    let member = t.login(EMAIL, PASSWORD).await.ok_or("the member could not sign in")?;
    let made = call(t, &member, ("POST", "/items/articles"), json!({"title": "Filled in by a preset"})).await?;
    let path = format!("/items/articles/{}", made["id"]);
    let read = call(t, &member, ("GET", &path), Value::Null).await;
    clean::remove(t, admin, vec![path]).await?;
    match read?["status"].as_str() {
        Some("archived") => Ok(()),
        other => Err(format!("the article of the member has the status {other:?}, not the preset")),
    }
}
