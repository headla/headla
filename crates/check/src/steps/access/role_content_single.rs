//! The one item of a single-item collection that a row policy closes (issue #1554). The step makes a role that may change `site_settings`
//! and a row policy that lets the change through for no item, and signs in as a person of that role. The page finds its item without an
//! id, so it learns the rights on it only after it has read it: it draws no Save, shows the read-only notice, and asks for no draft,
//! versions or scheduled changes, which the server refuses. The policy is then opened: the same page has Save and asks for all three, so
//! the first check cannot pass on a page that never asks. With `HEADLA_CHECK_SHOTS` set it takes the closed page, light, at 1440 and 390 px.
//!
//! The closest step is `role-content-rows` (`role_content_rows.rs`), which checks the same of an item opened by its id; it cannot be
//! extended, because no demo role may change the single item and not pass its row policy, and it signs in as the demo author only. What
//! the step makes is removed at the end and before it starts (`clean::around`), so a killed run fails no later one.

use super::based_on::expect;
use super::role_content::{drawn, WRITES};
use super::role_content_history::{answered, nothing_refused, open_panel};
use super::role_content_rows::pictures;
use crate::clean::{self, Names};
use crate::driver::Admin;
use crate::steps::auth::accounts::{api_login, make_user, PASSWORD};
use crate::target::{Request, Target};
use serde_json::{json, Value};
use std::future::Future;

crate::steps::auto_step!("role-content-single", 94, |c, r| {
    let began = std::time::Instant::now();
    let done = run(c.target, c.base).await;
    let passed = done.is_ok();
    r.record_timed("role-content-single", passed, done.unwrap_or_else(|e| e), began.elapsed());
});

const PASSED: &str = "the page of a single item that a row policy closes draws no Save, shows the read-only notice and sends no request that is refused; with the policy open it has Save and asks for the draft, the versions and the scheduled changes";
const PAGE: &str = "/admin/content/site_settings";
const EMAIL: &str = "settings-reader@example.com";
const ROLE: &str = "Settings readers";
const NAMES: Names<'static> = Names {
    users: &[EMAIL],
    roles: &[ROLE],
    ..Names::NONE
};

/// `checks` within their time, with the clean-up of `names` before and after them, outside that time (shared with `role_content_saved.rs`).
pub(super) async fn timed(t: &Target, admin: &str, names: Names<'_>, checks: impl Future<Output = Result<(), String>>) -> Result<(), String> {
    let limit = std::time::Duration::from_secs(180);
    let timed = async {
        let done = tokio::time::timeout(limit, checks).await;
        done.unwrap_or_else(|_| Err("timed out".into())).err().into_iter().collect()
    };
    let fails = clean::around(t, admin, names, timed).await;
    if fails.is_empty() { Ok(()) } else { Err(fails.join("; ")) }
}

async fn run(t: &Target, base: &str) -> Result<String, String> {
    let admin = t.admin_token().await?;
    timed(t, &admin, NAMES, checks(t, base, &admin)).await.map(|()| PASSED.into())
}

/// The role that may change the site settings, with a row policy that no item passes, and a person of it; the id of the policy.
async fn seed(t: &Target, admin: &str) -> Result<String, String> {
    let role = expect(t, admin, ("POST", "/roles", json!({"name": ROLE})), 200).await?;
    let role = role["id"].as_str().ok_or("the new role has no id")?;
    let grant = json!({"role": role, "collection": "site_settings", "privilege": "update"});
    expect(t, admin, ("POST", "/permissions", grant), 200).await?;
    let closed = json!({"role": role, "collection": "site_settings", "privilege": "update", "name": "No settings", "using": {"id": {"_lt": 0}}});
    let policy = expect(t, admin, ("POST", "/policies", closed), 200).await?;
    make_user(t, admin, EMAIL, &[role]).await?;
    let id = &policy["id"];
    id.as_str().map(String::from).or_else(|| id.as_i64().map(|n| n.to_string())).ok_or_else(|| format!("the new policy has no id: {policy}"))
}

/// The server closes the item to the person: they read it, may not change it, and each part of its history is refused. Gives its address.
async fn server(t: &Target) -> Result<String, String> {
    let (person, _) = api_login(t, EMAIL, PASSWORD).await?;
    let one = expect(t, &person, ("GET", "/items/site_settings", Value::Null), 200).await?;
    let item = format!("/items/site_settings/{}", one["id"]);
    let read = t.call(Request::new("GET", &format!("{item}?rights=update")).token(Some(&person))).await;
    let body: Value = serde_json::from_str(&read.text).map_err(|e| e.to_string())?;
    if body["rights"] != json!({"update": false}) {
        return Err(format!("the server's rights on the closed {item}: {} {}", read.status, read.text));
    }
    for part in ["draft", "revisions", "schedules"] {
        expect(t, &person, ("GET", &format!("{item}/{part}"), Value::Null), 403).await?;
    }
    Ok(item)
}

/// The page while the policy closes the item: read-only, and nothing it asks for is refused.
async fn closed(a: &Admin) -> Result<(), String> {
    nothing_refused(a, PAGE).await?;
    let shown = drawn(a, &WRITES).await;
    if !shown.is_empty() {
        return Err(format!("the closed single item draws {shown:?}"));
    }
    text_starts_alike(a).await
}

/// The text of every read-only value starts the same distance from the edge of its box: a Yes or No that is a plain badge on the box's own
/// colour (Maintenance mode: "No") must not keep the side padding, border or text style of its badge (issue #1580). Extends `closed` (it is the page that has them).
async fn text_starts_alike(a: &Admin) -> Result<(), String> {
    let starts: Vec<(String, f64, String)> = a
        .eval(
            "[...document.querySelectorAll('.read-value-text')].map(box => { const w = document.createTreeWalker(box.querySelector('.read-value-body') || box, NodeFilter.SHOW_TEXT); \
             let n; while ((n = w.nextNode()) && !n.textContent.trim()) {} if (!n) return null; const r = document.createRange(); r.selectNodeContents(n); \
             const c = getComputedStyle(n.parentElement); return [box.dataset.testid || '?', r.getBoundingClientRect().left - box.getBoundingClientRect().left, c.fontSize + ' ' + c.fontWeight + ' ' + c.color]; }).filter(Boolean)",
        )
        .await?;
    let first = starts.first().map_or(0.0, |s| s.1);
    let style = starts.first().map_or("", |s| s.2.as_str());
    let odd: Vec<&(String, f64, String)> = starts.iter().filter(|s| (s.1 - first).abs() > 0.5 || s.2 != style).collect();
    if starts.len() < 2 || !odd.is_empty() {
        return Err(format!("the text of the read-only values does not start at one distance from the edge or is not set in one size, weight and colour: {starts:?}"));
    }
    Ok(())
}

/// The page once the policy lets the change through: Save is there, and the draft and the history of `item` are asked for.
async fn open(a: &Admin, item: &str) -> Result<(), String> {
    a.goto(PAGE).await?;
    a.wait("[data-testid=save]").await?;
    open_panel(a).await?;
    a.wait("[data-testid=aside-schedules]").await?;
    a.settled().await?;
    let (read, refused) = (answered(a, 200).await?, answered(a, 403).await?);
    let missing: Vec<&str> = ["draft", "revisions", "schedules"].into_iter().filter(|part| !read.iter().any(|p| p.ends_with(&format!("{item}/{part}")))).collect();
    if missing.is_empty() && refused.is_empty() { Ok(()) } else { Err(format!("the open single item did not read {missing:?} of {item}; refused: {refused:?}")) }
}

async fn checks(t: &Target, base: &str, admin: &str) -> Result<(), String> {
    let policy = seed(t, admin).await?;
    let item = server(t).await?;
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    let result = async {
        a.goto("/admin/").await?;
        a.sign_in(EMAIL, PASSWORD).await?;
        closed(&a).await?;
        pictures(&a, "single-row-closed", Some(PAGE)).await?;
        a.resize(1440, 900).await?;
        let all = json!({"using": {"id": {"_gt": 0}}});
        expect(t, admin, ("PATCH", &format!("/policies/{policy}"), all), 200).await?;
        open(&a, &item).await
    }
    .await;
    a.close().await;
    result
}
