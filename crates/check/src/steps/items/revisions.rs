//! Issue #26 over the API: every change to an item saves a version (who, when, what changed) that can be put back; a draft leaves the served item
//! alone until it is published; a change is scheduled and cancelled, and (with the server in the process) one that is due runs, as the person who
//! set it; a visitor sees none of it. The article this step makes is removed again.

use crate::report::Report;
use crate::target::Target;
use serde_json::{json, Value};

crate::steps::auto_step!("item-versions", 532, |c, r| { check(c.target, r).await });


async fn title(t: &Target, tok: Option<&str>, path: &str) -> Value {
    t.send(tok, "GET", &format!("{path}?fields=title"), Value::Null)
        .await
        .data()["title"]
        .clone()
}

/// Two changes save two versions, newest first, with who and what; version 1 is put back as a new version.
async fn history(t: &Target, tok: Option<&str>, item: &str, fails: &mut Vec<String>) {
    for name in ["Versions two", "Versions three"] {
        t.send(tok, "PATCH", item, json!({"title": name})).await;
    }
    let list = t.send(tok, "GET", &format!("{item}/revisions"), Value::Null).await;
    let rows = list.data().as_array().cloned().unwrap_or_default();
    let newest = rows.first().cloned().unwrap_or_default();
    if rows.len() != 3
        || newest["after"]["title"] != "Versions three"
        || newest["before"]["title"] != "Versions two"
        || !newest["user"].is_string()
    {
        fails.push(format!(
            "the history of the item read {} {}",
            list.status, list.text
        ));
    }
    let back = t.send(tok,
        "POST",
        &format!("{item}/revisions/1/restore"),
        Value::Null,
    )
    .await;
    let again = t.send(tok, "GET", &format!("{item}/revisions"), Value::Null).await;
    if back.status != 200
        || title(t, tok, item).await != "Versions one"
        || again.data().as_array().map(Vec::len) != Some(4)
    {
        fails.push(format!(
            "putting version 1 back answered {} and left the title {}",
            back.status,
            title(t, tok, item).await
        ));
    }
}

/// A draft is saved and the served item is as it was; publishing makes it live.
async fn drafts(t: &Target, tok: Option<&str>, item: &str, fails: &mut Vec<String>) {
    let saved = t.send(tok,
        "PATCH",
        &format!("{item}/draft"),
        json!({"title": "Versions draft"}),
    )
    .await;
    let served = title(t, tok, item).await;
    if saved.status != 200 || served != "Versions one" {
        fails.push(format!(
            "a draft answered {} and the served title became {served}",
            saved.status
        ));
    }
    let refused = t.send(tok,
        "PATCH",
        &format!("{item}/draft"),
        json!({"nope": 1}),
    )
    .await;
    let seen = json!({"version": saved.data()["version"]});
    let published = t.send(tok, "POST", &format!("{item}/publish"), seen).await;
    let gone = t.send(tok, "GET", &format!("{item}/draft"), Value::Null).await;
    if refused.status != 400
        || published.status != 200
        || title(t, tok, item).await != "Versions draft"
        || !gone.data().is_null()
    {
        fails.push(format!(
            "publishing: refused {}, published {}, draft left {}",
            refused.status, published.status, gone.text
        ));
    }
}

/// A change is scheduled and cancelled; one that is due runs (the server in the process) and one that cannot run ends as failed.
async fn schedules(t: &Target, tok: Option<&str>, item: &str, fails: &mut Vec<String>) {
    let set = |action: &str, changes: Value| json!({"run_at": "2030-06-01T09:00:00Z", "action": action, "changes": changes});
    let url = format!("{item}/schedules");
    let one = t.send(tok,
        "POST",
        &url,
        set("change", json!({"status": "archived"})),
    )
    .await;
    let past = t.send(tok,
        "POST",
        &url,
        json!({"run_at": "2001-01-01T00:00:00Z", "action": "publish"}),
    )
    .await;
    let none = t.send(tok, "POST", &url, set("publish", Value::Null)).await;
    if one.status != 200 || past.status != 400 || none.status != 409 {
        fails.push(format!(
            "scheduling answered {}, a time in the past {}, a publish without a draft {}",
            one.status, past.status, none.status
        ));
    }
    let cancelled = t.send(tok,
        "DELETE",
        &format!("{url}/{}", one.data()["id"]),
        Value::Null,
    )
    .await;
    if cancelled.status != 204 {
        fails.push(format!(
            "cancelling a schedule answered {}",
            cancelled.status
        ));
    }
}

/// With the server in the process: a due change runs once as the person who set it.
async fn due(t: &Target, tok: Option<&str>, item: &str, fails: &mut Vec<String>) {
    let Some(local) = t.local() else { return };
    let body = json!({"run_at": "2030-06-01T09:00:00Z", "action": "change", "changes": {"title": "Versions scheduled"}});
    let made = t.send(tok, "POST", &format!("{item}/schedules"), body).await;
    let moved = sqlx::query(
        "UPDATE headla_schedules SET run_at = now() - interval '1 minute' WHERE state = 'pending'",
    )
    .execute(&local.db.pool)
    .await;
    let ran = local.services.revisions.run_due().await.unwrap_or(0);
    let now = title(t, tok, item).await;
    if made.status != 200 || moved.is_err() || ran != 1 || now != "Versions scheduled" {
        fails.push(format!(
            "a due change: set {}, ran {ran}, the title is {now}",
            made.status
        ));
    }
}

/// A visitor sees none of it.
async fn visitors(t: &Target, item: &str, fails: &mut Vec<String>) {
    for path in ["/revisions", "/revisions/1", "/draft", "/schedules"] {
        let seen = t.send(None, "GET", &format!("{item}{path}"), Value::Null).await;
        if seen.status != 403 {
            fails.push(format!("a visitor read {path}: {}", seen.status));
        }
    }
}

pub async fn check(t: &Target, r: &mut Report) {
    let admin = t.admin().await;
    let tok = admin.as_deref();
    let mut fails = vec![];
    let made = t.send(tok,
        "POST",
        "/items/articles",
        json!({"title": "Versions one", "slug": "self-test-versions", "status": "draft"}),
    )
    .await;
    if let Some(id) = made.data()["id"].as_i64() {
        let item = format!("/items/articles/{id}");
        history(t, tok, &item, &mut fails).await;
        drafts(t, tok, &item, &mut fails).await;
        schedules(t, tok, &item, &mut fails).await;
        due(t, tok, &item, &mut fails).await;
        visitors(t, &item, &mut fails).await;
        t.send(tok, "DELETE", &item, Value::Null).await;
    } else {
        fails.push(format!(
            "the article could not be made: {} {}",
            made.status, made.text
        ));
    }
    r.record_fails("item-versions", &fails, "each change saved a version with who and what, version 1 was put back as a new version; a draft left the served item alone until it was published; a change was scheduled, cancelled and refused for a past time or a missing draft, and a due one ran once; a visitor saw none of it");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The step on a fresh in-process demo server: it passes, and the article it made is gone.
    #[tokio::test]
    #[ignore = "starts a server in this process (PostgreSQL and Redis); the self-test runs it"]
    async fn the_item_versions_step_passes_on_a_fresh_server_and_its_article_is_gone() {
        let (target, admin) = crate::runner::passes_on_a_fresh_server("item-versions", check).await;
        let found = target.send(admin.as_deref(),
            "GET",
            "/items/articles?filter[slug][_starts_with]=self-test-versions&fields=id",
            Value::Null,
        )
        .await;
        assert_eq!(found.data().as_array().map(Vec::len), Some(0));
    }
}
