//! Issue #1936 in the browser: what a draft links to is named before it can be published. While the name is read, Publish and the form of a schedule wait
//! and say why; then the notice and the form name the linked item, and a moment is written whole. The closest step, `draft-changed`
//! (`draft_changed.rs`), has a draft of plain texts, which are there at once, and is at the limit of its length.

use super::draft_changed::{pictures, NOTICE, PUBLISH};
use crate::driver::Admin;
use crate::target::Target;
use serde_json::{json, Value};

crate::steps::auto_step!("draft-links", 399, |c, r| {
    if let Some(admin) = c.admin {
        let fails: Vec<String> = around(admin, c.target).await.err().into_iter().collect();
        r.record_fails("draft-links", &fails, "a draft that links to an item is published, now or at a time, only once the name of the item is there; the name and the whole moment are shown");
    }
});

const NAME: &str = "Selftest linked author";

async fn around(a: &Admin, t: &Target) -> Result<(), String> {
    let token = t.admin_token().await?;
    let made = async |path: &'static str, body: Value| {
        let made = t.data(&token, "POST", path, body).await;
        made["id"].as_i64().map(|id| (id, format!("{path}/{id}"))).ok_or(format!("{path}: {made}"))
    };
    let (author, author_path) = made("/items/authors", json!({ "name": NAME })).await?;
    let new = json!({"title": "Opening hours", "slug": "selftest-draft-links", "status": "draft"});
    let done = match made("/items/articles", new).await {
        Ok((_, article)) => {
            let done = linked(a, t, (&token, &article, author)).await;
            t.send(Some(&token), "DELETE", &article, Value::Null).await;
            done
        }
        Err(e) => Err(e),
    };
    t.send(Some(&token), "DELETE", &author_path, Value::Null).await;
    done
}

/// Do Publish and the button that sets a schedule wait?
fn waits(so: bool) -> String {
    let one = |id: &str| format!("document.querySelector('[data-testid={id}]')?.getAttribute('aria-disabled') === '{so}'");
    format!("{} && {}", one("draft-publish"), one("schedule-set"))
}

async fn linked(a: &Admin, t: &Target, (token, article, author): (&str, &str, i64)) -> Result<(), String> {
    let draft = format!("{article}/draft");
    t.send(Some(token), "PATCH", &draft, json!({"title": "Winter opening hours"})).await;
    a.goto(&article.replace("/items/", "/admin/content/")).await?;
    a.wait(NOTICE).await?;
    if a.count("[data-testid=toggle-aside].active").await == 0 {
        a.click("[data-testid=toggle-aside]").await?;
    }
    a.wait("[data-testid=schedule-set]").await?;
    a.wait_until("a draft without a link waits for nothing", &waits(false)).await?;
    let link = json!({"author": author, "published_on": "2026-01-31T09:30:15Z"});
    t.send(Some(token), "PATCH", &draft, link).await;
    a.click(PUBLISH).await?;
    a.wait_until("the draft was changed", "!!document.querySelector('[data-testid=draft-changed]')").await?;
    a.settled().await?;
    a.dismiss_toasts().await?;
    // The names are asked for again on a page that is loaded anew: their requests are held.
    let held = a.hold("/items/authors?limit=*").await?;
    let early = early(a, article).await;
    a.let_go(held).await;
    early?;
    if t.data(token, "GET", article, Value::Null).await["title"] != "Opening hours" {
        return Err("a draft whose link was not named went live".into());
    }
    a.wait_until("both go on", &waits(false)).await?;
    for list in ["draft-values", "schedule-draft-values"] {
        let said = a.text(&format!("[data-testid={list}]")).await?;
        if !said.contains(NAME) || !said.contains("Jan 31, 2026 at 09:30:15 UTC") {
            return Err(format!("{list} says {said:?}"));
        }
    }
    pictures(a, "draft-links-notice", NOTICE).await?;
    pictures(a, "draft-links-form", "[data-testid=aside-schedules]").await?;
    a.click(PUBLISH).await?;
    a.wait_toast("Draft published").await?;
    match t.data(token, "GET", article, Value::Null).await["author"] == author {
        true => Ok(()),
        false => Err("the link is not live".into()),
    }
}

/// While the names are read: both wait, and a press says why.
async fn early(a: &Admin, article: &str) -> Result<(), String> {
    a.goto(&article.replace("/items/", "/admin/content/")).await?;
    a.wait(NOTICE).await?;
    a.wait("[data-testid=schedule-set]").await?;
    a.wait_until("both wait for the name", &waits(true)).await?;
    a.click(PUBLISH).await?;
    a.wait_toast("still being loaded").await
}
