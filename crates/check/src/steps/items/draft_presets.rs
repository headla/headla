//! Issue #1853: "Save as draft" by a person whose permission fills in the status of an article. What their own save put into the draft is no change by
//! somebody else, so Publish is not held back; a status that somebody else sends to the draft afterwards is, and the refusal is one message.
//!
//! The closest step is `draft-changed` (`draft_changed.rs`), by the administrator, whom no permission fills in anything for; this one needs a role and a
//! person of its own, a second browser and the clean-up of all that. The values themselves are proven in `presets_saved.rs` of `headla-services`.
//!
//! Issue #1884: that person may change the email of an author and not read it (it is no part of the public grant). A draft that holds one says so in
//! its notice and beside the form that schedules its publish, without the name of the field, also when the email is all it holds; a draft that is shown whole does not say it.
//! Issue #1936: when somebody changes only that email, Publish waits too, in words that say why nothing else looks changed.

use crate::clean::{as_admin, Names};
use crate::driver::Admin;
use crate::steps::auth::accounts::{make_user, PASSWORD};
use crate::target::Target;
use serde_json::{json, Value};

crate::steps::auto_step!("draft-presets", 399, |c, r| {
    let fails = as_admin(c.target, NAMES, async |admin| run(c.target, c.base, admin).await).await;
    r.record_fails("draft-presets", &fails, "a draft whose status was filled in by the permission of the person who saved it is published at once; after somebody else sent another status to it, it is not, and the page says so once; a draft with a field they may not read says that it holds more and does not name it");
});

const ROLE: &str = "Draft title writers";
const EMAIL: &str = "draft-title-writer@example.com";
const NAMES: Names<'static> = Names {
    users: &[EMAIL],
    roles: &[ROLE],
    ..Names::NONE
};
const TITLE: &str = "[data-testid=field-title]";
const PUBLISH: &str = "[data-testid=draft-publish]";
const CHANGED: &str = "!!document.querySelector('[data-testid=draft-changed]')";

/// A person who may change only the title of an article, which archives it, and the email of an author, and an article; both are gone at the end.
async fn run(t: &Target, base: &str, admin: &str) -> Result<(), String> {
    let token = Some(admin);
    let role = t.data(admin, "POST", "/roles", json!({"name": ROLE})).await["id"].clone();
    let role = role.as_str().ok_or("the role could not be made")?;
    let read = json!({"role": role, "collection": "articles", "privilege": "select"});
    let write = json!({"role": role, "collection": "articles", "privilege": "update", "columns": ["title"], "presets": {"status": "archived"}});
    let email = json!({"role": role, "collection": "authors", "privilege": "update", "columns": ["email"]});
    for grant in [read, write, email] {
        let set = t.send(token, "POST", "/permissions", grant).await;
        if set.status != 200 {
            return Err(format!("a permission was not saved: {}", set.text));
        }
    }
    make_user(t, admin, EMAIL, &[role]).await?;
    let new = json!({"title": "Live", "slug": "selftest-draft-presets", "status": "draft"});
    let made = t.data(admin, "POST", "/items/articles", new).await;
    let item = format!("/items/articles/{}", made["id"].as_i64().ok_or("the article could not be made")?);
    let done = in_browser(t, base, (admin, &item)).await;
    t.send(token, "DELETE", &item, Value::Null).await;
    done
}

async fn in_browser(t: &Target, base: &str, of: (&str, &str)) -> Result<(), String> {
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    let done = async {
        a.goto("/admin/").await?;
        a.sign_in(EMAIL, PASSWORD).await?;
        let admin = of.0;
        a.goto(&of.1.replace("/items/", "/admin/content/")).await?;
        drafts(&a, t, of).await?;
        unread(&a, t, admin).await.map_err(|e| format!("a field that is not shown: {e}"))
    };
    let done = done.await;
    a.close().await;
    done
}

/// Save `title` as a draft in the form; the notice of the draft is there, and does not say that somebody changed it.
async fn save(a: &Admin, title: &str) -> Result<(), String> {
    a.wait(TITLE).await?;
    a.settled().await?;
    a.set_value(TITLE, title).await?;
    a.pick_from_menu("[data-testid=save-more]", "[data-testid=save-draft]").await?;
    a.wait_toast("Draft saved").await?;
    a.wait_until("the notice names the status", "(document.querySelector('[data-testid=draft-notice]')?.innerText ?? '').includes('Status')").await?;
    a.settled().await?;
    if a.eval::<bool>(CHANGED).await? {
        return Err(format!("the draft {title:?} that the person saved is said to be changed"));
    }
    Ok(())
}

async fn drafts(a: &Admin, t: &Target, (admin, item): (&str, &str)) -> Result<(), String> {
    let live = async || {
        let live = t.send(Some(admin), "GET", item, Value::Null).await;
        (live.data()["title"].clone(), live.data()["status"].clone())
    };
    save(a, "First").await?;
    a.click(PUBLISH).await?;
    a.wait_toast("Draft published").await?;
    let first = (json!("First"), json!("archived"));
    if live().await != first {
        return Err(format!("the item holds {:?} after the publish", live().await));
    }
    a.wait_until("the draft is gone", "!document.querySelector('[data-testid=draft-notice]')").await?;
    save(a, "Second").await?;
    // Somebody else sends the very field that the permission filled in.
    t.send(Some(admin), "PATCH", &format!("{item}/draft"), json!({"status": "published"})).await;
    a.click(PUBLISH).await?;
    a.wait_until("the notice says that the draft was changed", CHANGED).await?;
    a.wait_toast("Load it into the form").await?;
    if live().await != first {
        return Err(format!("a draft that was not looked at went live: {:?}", live().await));
    }
    Ok(())
}

const NOTICE: &str = "[data-testid=draft-notice]";
const PANEL: &str = "[data-testid=aside-schedules]";
const ALONE: &str = "Publishing it changes fields that are not shown to you.";
const ALSO: &str = "Publishing it also changes fields that are not shown to you.";

/// Is what the notice and the form of a schedule say of the draft as it should be: with the `warning` in both ("": in neither), no name of the email, no code in place of a person
/// (the one who saved it is not in the list of people that this person may read), and
/// no list of fields that begins and names none?
async fn said(a: &Admin, item: &str, warning: &str) -> Result<(), String> {
    a.goto(&item.replace("/items/", "/admin/content/")).await?;
    a.wait(NOTICE).await?;
    if a.count("[data-testid=toggle-aside].active").await == 0 {
        a.click("[data-testid=toggle-aside]").await?;
    }
    a.wait("[data-testid=schedule-draft]").await?;
    a.settled().await?;
    for (block, line) in [(NOTICE, "[data-testid=draft-hidden]"), (PANEL, "[data-testid=schedule-draft-hidden]")] {
        let (text, warns) = (a.text(block).await?, a.text(line).await?);
        // They may not read people, so who saved the draft is said in words and never by an id (issue #1957).
        let unnamed = block != NOTICE || text.contains("Saved by: Someone you cannot see.");
        if warns.trim() != warning || text.to_lowercase().contains("email") || text.contains(": .") || !unnamed {
            return Err(format!("{block} says {text:?}, with the warning {warns:?}"));
        }
    }
    let versions = a.text("[data-testid=versions-list]").await?;
    if !versions.contains("Someone you cannot see") {
        return Err(format!("the versions name who saved them as {versions:?}"));
    }
    Ok(())
}

/// The drafts of an author that the administrator makes for it; the author is gone at the end.
async fn unread(a: &Admin, t: &Target, admin: &str) -> Result<(), String> {
    let made = t.data(admin, "POST", "/items/authors", json!({"name": "Selftest draft author"})).await;
    let item = format!("/items/authors/{}", made["id"].as_i64().ok_or("the author could not be made")?);
    let done = told(a, t, (admin, &item)).await;
    t.send(Some(admin), "DELETE", &item, Value::Null).await;
    done
}

/// The administrator writes the email into the draft: the person is told that there is more, and their publish makes the email live.
async fn told(a: &Admin, t: &Target, (admin, item): (&str, &str)) -> Result<(), String> {
    let (token, draft) = (Some(admin), format!("{item}/draft"));
    t.send(token, "PATCH", &draft, json!({"bio": "Writes about food and travel."})).await;
    said(a, item, "").await?;
    t.send(token, "PATCH", &draft, json!({"email": "theirs@example.com"})).await;
    said(a, item, ALSO).await?;
    // Only the email is changed while the page is open: the first press is refused, and the notice says why in one sentence of its own.
    t.send(token, "PATCH", &draft, json!({"email": "since@example.com"})).await;
    a.click(PUBLISH).await?;
    a.wait_until("the notice says that the draft was changed", CHANGED).await?;
    a.wait_toast("Load it into the form first").await?;
    for block in ["draft-changed", "schedule-draft-changed"] {
        let said = a.text(&format!("[data-testid={block}]")).await?;
        if !said.starts_with("This draft was saved again.") {
            return Err(format!("{block} says {said:?} of a change that is not shown"));
        }
    }
    if a.count("[data-testid=draft-hidden], [data-testid=schedule-draft-hidden]").await != 0 {
        return Err("the fields that are not shown are spoken of twice".into());
    }
    pictures(a, "draft-hidden-changed").await?;
    a.click("[data-testid=draft-load]").await?;
    a.wait_until("nothing is unseen any more", &format!("!({CHANGED})")).await?;
    pictures(a, "draft-hidden").await?;
    // The email is all it holds.
    t.send(token, "DELETE", &draft, Value::Null).await;
    t.send(token, "PATCH", &draft, json!({"email": "alone@example.com"})).await;
    said(a, item, ALONE).await?;
    pictures(a, "draft-hidden-alone").await?;
    a.click(PUBLISH).await?;
    a.wait_toast("Draft published").await?;
    let live = t.send(token, "GET", item, Value::Null).await;
    if live.data()["email"] != "alone@example.com" {
        return Err(format!("the author holds {}", live.data()));
    }
    Ok(())
}

/// The notice and the form of a schedule at 1440 and 390 px: nothing of them is cut off or outside the window, the warning starts where the text above
/// it starts, and a picture when the run asks for pictures.
async fn pictures(a: &Admin, name: &str) -> Result<(), String> {
    const WHO: &str = "[...document.querySelectorAll('.version-btn')].some(e => /[0-9a-f]{8}-[0-9a-f]{4}/.test(e.innerText))";
    const LOOK: &str = "(() => { const out = []; for (const [w, above] of [['draft-hidden', '.draft-text > span'], ['schedule-draft-hidden', '[data-testid=schedule-draft]']]) { \
        const e = document.querySelector(`[data-testid=${w}]`), o = document.querySelector(above); if (!e?.getClientRects().length) continue; \
        const r = e.getBoundingClientRect(), b = o.getBoundingClientRect(); \
        if (Math.abs(r.left - b.left) > 1) out.push(`${w} starts at ${r.left}, the text above at ${b.left}`); \
        if (r.top < b.bottom - 0.5) out.push(`${w} lies over the text above`); \
        if (e.scrollWidth > e.clientWidth + 1 || r.right > innerWidth + 0.5) out.push(`${w} is cut off`); } \
        const bs = [...document.querySelectorAll('.draft-actions .btn')].map(b => b.getBoundingClientRect()); \
        if (new Set(bs.map(b => Math.round(b.top))).size > 1 && new Set(bs.map(b => Math.round(b.width))).size > 1) out.push('the buttons of the notice stand in ragged rows'); \
        const head = document.querySelector('.aside-head')?.getBoundingClientRect(), t = document.querySelector('[data-testid=aside-schedules] h3')?.getBoundingClientRect(); \
        if (FORM && t.top < head.bottom - 0.5) out.push('the heading lies under the head of the panel'); return out.join('; '); })()";
    a.dismiss_toasts().await?;
    for (width, height, block) in [(1440, 900, NOTICE), (390, 844, PANEL), (390, 844, NOTICE)] {
        a.resize(width, height).await?;
        let panel = block == PANEL;
        if !panel {
            if width < 900 {
                a.close_aside().await?;
            }
        } else if a.count("[data-testid=toggle-aside].active").await == 0 {
            a.click("[data-testid=toggle-aside]").await?;
        }
        a.wait(block).await?;
        let at = if panel { "start" } else { "center" };
        a.eval::<bool>(&format!("(document.querySelector('{block}').scrollIntoView({{ block: '{at}' }}), true)")).await?;
        a.settled().await?;
        let faults: String = a.eval(&LOOK.replace("FORM", if panel { "true" } else { "false" })).await?;
        if a.eval::<bool>(WHO).await? {
            return Err("a version names who made it by an id".into());
        }
        if !faults.is_empty() {
            return Err(format!("{block} at {width} px: {faults}"));
        }
        let part = if panel { "form" } else { "notice" };
        if let Some(path) = crate::env::review_shot(&format!("{name}-{part}-{width}")) {
            a.screenshot(&path).await?;
        }
    }
    a.resize(1440, 900).await
}
