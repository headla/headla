//! Issue #1853 in the browser: what is published is what the person has seen. A draft that somebody changed after the page showed it is not
//! published: the page says so, shows the new one and publishes that. A scheduled publish is for the draft the panel describes: when the draft
//! changes, the list says that it will not be published, and at its time it ends as failed. The closest step, `versions-ui` (`versions.rs`), has one
//! person who saves and publishes; its article is changed by nobody else, and it works through a whole history first.
//!
//! Issue #1936: the first draft a page shows is shown with its values, beside the form of a schedule too; a draft that lost a field, or was only saved
//! again, is another draft; and the person's own save is no change by somebody else, also while the page has not read the draft again.

use crate::driver::Admin;
use crate::target::Target;
use serde_json::{json, Value};

crate::steps::auto_step!("draft-changed", 399, |c, r| {
    if let Some(admin) = c.admin {
        let fails: Vec<String> = around(admin, c.target).await.err().into_iter().collect();
        r.record_fails("draft-changed", &fails, "a draft that was changed after the page showed it is not published, the page says so and publishes the new one; a draft is shown with its values, one that lost a field counts as changed, and the own save does not, before and after it is read again; a scheduled publish of a changed draft is shown as such and ends as failed");
    }
});

pub(super) const NOTICE: &str = "[data-testid=draft-notice]";
pub(super) const PUBLISH: &str = "[data-testid=draft-publish]";
const CHANGED: &str = "!!document.querySelector('[data-testid=draft-changed]')";
const SCHEDULED: &str = "(document.querySelector('[data-testid=schedules-list]')?.innerText ?? '')";

/// The article of the step, and who changes its draft over the API while the page is open.
struct Article<'a> {
    t: &'a Target,
    token: String,
    id: i64,
}

impl Article<'_> {
    async fn ask(&self, method: &'static str, rest: &str, body: Value) -> Value {
        let path = format!("/items/articles/{}{rest}", self.id);
        self.t.data(&self.token, method, &path, body).await
    }

    async fn draft(&self, title: &str) {
        self.ask("PATCH", "/draft", json!({ "title": title })).await;
    }

    async fn is_live(&self, title: &str) -> Result<(), String> {
        let live = self.ask("GET", "", Value::Null).await["title"].clone();
        if live == title { Ok(()) } else { Err(format!("the item holds {live}, not {title:?}")) }
    }
}

async fn around(a: &Admin, t: &Target) -> Result<(), String> {
    let token = t.admin_token().await?;
    let new = json!({"title": "Opening hours", "slug": "selftest-draft-changed", "status": "draft"});
    let made = t.data(&token, "POST", "/items/articles", new).await;
    let id = made["id"].as_i64().ok_or("the article could not be made")?;
    let article = Article { t, token, id };
    let done = async {
        published(a, &article).await.map_err(|e| format!("Publish: {e}"))?;
        lost_a_field(a, &article).await.map_err(|e| format!("a field that went: {e}"))?;
        own_save(a, &article).await.map_err(|e| format!("the own save: {e}"))?;
        read_later(a, &article).await.map_err(|e| format!("a panel opened later: {e}"))?;
        scheduled(a, &article).await.map_err(|e| format!("a schedule: {e}"))
    };
    let done = done.await;
    article.ask("DELETE", "", Value::Null).await;
    done
}

/// The page of the article with its right panel, once it shows the draft.
async fn open(a: &Admin, id: i64) -> Result<(), String> {
    a.goto(&format!("/admin/content/articles/{id}")).await?;
    a.wait(NOTICE).await?;
    if !a.eval::<bool>("!!document.querySelector('[data-testid=aside-versions]')").await? {
        a.click("[data-testid=toggle-aside]").await?;
    }
    a.wait("[data-testid=schedule-set]").await
}

/// The draft holds `title`, and the notice and the form of a schedule show that value.
async fn shows(a: &Admin, title: &str) -> Result<(), String> {
    for list in ["draft-values", "schedule-draft-values"] {
        let shown = format!("(document.querySelector('[data-testid={list}] dd')?.innerText ?? '') === {title:?}");
        a.wait_until(&format!("the value {title:?} in {list}"), &shown).await?;
    }
    Ok(())
}

/// Somebody throws the draft away and saves one with a field less, whose value the page has shown: it is another draft all the same.
async fn lost_a_field(a: &Admin, article: &Article<'_>) -> Result<(), String> {
    article.ask("PATCH", "/draft", json!({"title": "Kept", "slug": "selftest-draft-went"})).await;
    open(a, article.id).await?;
    article.ask("DELETE", "/draft", Value::Null).await;
    article.draft("Kept").await;
    a.click(PUBLISH).await?;
    a.wait_until("the notice says that the draft was changed", CHANGED).await?;
    a.click(PUBLISH).await?;
    article.is_live("Winter opening hours").await?;
    a.click("[data-testid=draft-load]").await?;
    a.wait_until("nothing is unseen any more", &format!("!({CHANGED})")).await?;
    shows(a, "Kept").await
}

/// "Save without publishing" over a draft, while the page waits for the draft it asks for again: the notice and the form of a schedule show what was
/// saved, and nobody else is said to have changed it.
async fn own_save(a: &Admin, article: &Article<'_>) -> Result<(), String> {
    article.draft("Before").await;
    open(a, article.id).await?;
    a.set_value("[data-testid=field-title]", "Saved here").await?;
    let mut held = a.hold(&format!("/items/articles/{}/draft", article.id)).await?;
    a.pick_from_menu("[data-testid=save-more]", "[data-testid=save-draft]").await?;
    if !a.one_held_by(&mut held, "PATCH").await {
        return Err("no save was sent".into());
    }
    a.send_held(&mut held).await;
    let read = a.one_held_by(&mut held, "GET").await;
    let early = async {
        a.wait_toast("Draft saved").await?;
        shows(a, "Saved here").await.map_err(|e| format!("before the draft is read again: {e}"))?;
        if a.eval::<bool>(CHANGED).await? {
            return Err("the draft the person saved is said to be changed, before it is read again".to_string());
        }
        Ok(())
    };
    let early = early.await;
    a.let_go(held).await;
    early?;
    if !read {
        return Err("the page did not ask for the draft again".into());
    }
    a.settled().await?;
    if a.eval::<bool>(CHANGED).await? {
        return Err("the draft the person saved is said to be changed".into());
    }
    shows(a, "Saved here").await
}

async fn published(a: &Admin, article: &Article<'_>) -> Result<(), String> {
    article.draft("Summer opening hours").await;
    open(a, article.id).await?;
    shows(a, "Summer opening hours").await?;
    pictures(a, "draft-values-notice", NOTICE).await?;
    pictures(a, "draft-values-form", "[data-testid=aside-schedules]").await?;
    if a.eval::<bool>(CHANGED).await? {
        return Err("a draft that nobody changed is said to be changed".into());
    }
    article.draft("Winter opening hours").await;
    a.click(PUBLISH).await?;
    a.wait_toast("Load it into the form").await?;
    a.wait_until("the notice says that the draft was changed", CHANGED).await?;
    // A second press does not publish what the person has not looked at: it says what to do first.
    a.click(PUBLISH).await?;
    a.wait_toast("Load it into the form").await?;
    // The refusal and the second press say it in one message beside the notice.
    let said = a.count("[data-testid=toast-error]").await;
    if said > 1 {
        return Err(format!("two refusals of a publish show {said} messages"));
    }
    article.is_live("Opening hours").await?;
    // On a phone the message lies over the bar at the top and covers nothing under it.
    a.resize(390, 844).await?;
    let covers = "(() => { const t = document.querySelector('[data-testid=toast-error]')?.getBoundingClientRect(); return t ? t.bottom : 0; })()";
    let bar = "document.querySelector('[data-testid=app-header]').getBoundingClientRect().bottom";
    if !a.eval::<bool>(&format!("{covers} <= {bar}")).await? {
        return Err("the message of a refused publish covers more than the bar at the top".into());
    }
    pictures(a, "draft-changed-notice", NOTICE).await?;
    a.click("[data-testid=draft-load]").await?;
    a.wait_until("the form shows the new draft", "document.querySelector('[data-testid=field-title]')?.value === 'Winter opening hours'").await?;
    a.wait_until("nothing is unseen any more", &format!("!({CHANGED})")).await?;
    a.click(PUBLISH).await?;
    a.wait_toast("Draft published").await?;
    article.is_live("Winter opening hours").await
}

/// The draft changes after the page showed it, and the panel, which is opened then, reads the new one: the page says that it was changed too, and
/// "Load into the form" loads the one that the panel describes.
async fn read_later(a: &Admin, article: &Article<'_>) -> Result<(), String> {
    article.draft("Shown").await;
    open(a, article.id).await?;
    a.close_aside().await?;
    article.draft("Read later").await;
    if a.eval::<bool>(CHANGED).await? {
        return Err("the page knows of the change before the panel was opened".into());
    }
    a.click("[data-testid=toggle-aside]").await?;
    a.wait_until("the form waits", &waits(true)).await?;
    a.wait_until("the notice says that the draft was changed", CHANGED).await?;
    a.click("[data-testid=draft-load]").await?;
    a.wait_until("the form shows the new draft", "document.querySelector('[data-testid=field-title]')?.value === 'Read later'").await?;
    a.wait_until("the form goes on", &waits(false)).await
}

/// Does the form of a schedule wait until the draft was loaded?
fn waits(so: bool) -> String {
    format!("document.querySelector('[data-testid=schedule-set]')?.getAttribute('aria-disabled') === '{so}'")
}

async fn scheduled(a: &Admin, article: &Article<'_>) -> Result<(), String> {
    article.draft("Autumn opening hours").await;
    open(a, article.id).await?;
    let said = a.text("[data-testid=schedule-draft]").await?;
    if !said.contains("It changes: Title") {
        return Err(format!("the form describes the draft as {said:?}"));
    }
    a.type_into("[data-testid=schedule-at-date]", "2030-06-01").await?;
    a.press("Tab").await?;
    a.wait_until("a day and a time", "(document.querySelector('[data-testid=schedule-at]')?.dataset.value ?? '').startsWith('2030-06-01T')").await?;
    // The day that was typed as digits is written out, as the list of changes writes it.
    a.wait_until("the time in words", "(document.querySelector('[data-testid=schedule-at-moment]')?.innerText ?? '').startsWith('Jun 1, 2030 at ')").await?;
    // The draft changes between the look at the panel and the click.
    article.draft("Longer autumn hours").await;
    a.click("[data-testid=schedule-set]").await?;
    a.wait_until("the refusal", "(document.querySelector('[data-testid=schedule-error]')?.innerText ?? '').includes('The draft was changed')").await?;
    a.wait_until("the form waits", &waits(true)).await?;
    a.click("[data-testid=schedule-set]").await?;
    a.wait_toast("Load it into the form").await?;
    let set = article.ask("GET", "/schedules", Value::Null).await;
    if set != json!([]) {
        return Err(format!("a draft that was not looked at is scheduled: {set}"));
    }
    pictures(a, "draft-changed-form", "[data-testid=aside-schedules]").await?;
    a.click("[data-testid=draft-load]").await?;
    a.wait_until("the form goes on", &waits(false)).await?;
    a.click("[data-testid=schedule-set]").await?;
    a.wait_toast("Change scheduled").await?;
    a.wait_until("the schedule waits", &format!("{SCHEDULED}.includes('Waiting')")).await?;
    article.draft("Spring opening hours").await;
    open(a, article.id).await?;
    a.wait_until("the changed draft beside its schedule", &format!("{SCHEDULED}.includes('Will not be published')")).await?;
    pictures(a, "draft-changed-schedule", "[data-testid=aside-schedules]").await?;
    ran(a, article).await
}

/// With the server in the process: the time comes, and the schedule ends as failed with the reason.
async fn ran(a: &Admin, article: &Article<'_>) -> Result<(), String> {
    let Some(local) = article.t.local() else { return Ok(()) };
    let due = "UPDATE headla_schedules SET run_at = now() - interval '1 minute' WHERE state = 'pending' AND collection = 'articles' AND item_key = $1";
    let moved = sqlx::query(due).bind(article.id.to_string()).execute(&local.db.pool).await;
    moved.map_err(|e| e.to_string())?;
    local.services.revisions.run_due().await.map_err(|e| e.to_string())?;
    article.is_live("Winter opening hours").await?;
    let draft = article.ask("GET", "/draft", Value::Null).await;
    if draft["data"]["title"] != "Spring opening hours" {
        return Err(format!("the draft is {draft}"));
    }
    open(a, article.id).await?;
    let failed = "Failed: The draft was changed after this was scheduled.";
    a.wait_until("the failed schedule", &format!("{SCHEDULED}.includes({failed:?})")).await
}

/// What a person would see of the block `of`: no text is cut off, its buttons are as high as each other in one row and as wide on a phone, "Cancel" starts
/// where the text above it does, and the parts of a form do not touch.
fn look(of: &str) -> String {
    format!(
        "(() => {{ const b = document.querySelector('{of}'); if (!b) return 'not there'; const out = []; \
         b.querySelectorAll('*').forEach(e => {{ if (e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflow !== 'visible') out.push(e.className + ' is cut off'); }}); \
         const r = b.getBoundingClientRect(); if (r.left < 0 || r.right > innerWidth + 0.5) out.push('outside the window'); \
         const hs = new Set([...b.querySelectorAll('.draft-actions .btn')].map(e => Math.round(e.getBoundingClientRect().height))); if (hs.size > 1) out.push('buttons of ' + [...hs] + ' px'); \
         const ws = new Set([...b.querySelectorAll('.draft-actions .btn')].map(e => Math.round(e.getBoundingClientRect().width))); if (innerWidth <= 600 && ws.size > 1) out.push('buttons ' + [...ws] + ' px wide'); \
         const c = b.querySelector('[data-testid^=cancel-schedule]'); if (c && Math.abs(c.getBoundingClientRect().left - c.parentElement.getBoundingClientRect().left) > 1) out.push('Cancel is not under the text above it'); \
         const f = [...b.querySelectorAll('.schedule-form > *')].map(e => e.getBoundingClientRect()); if (f.some((r, i) => i && r.top - f[i - 1].bottom < 8)) out.push('parts of the form touch'); \
         return out.join('; '); }})()"
    )
}

/// The block at 1440 and 390 px: its look, and a picture of the page when the run asks for pictures.
pub(super) async fn pictures(a: &Admin, name: &str, of: &str) -> Result<(), String> {
    a.dismiss_toasts().await?;
    for (w, h) in [(390, 844), (1440, 900)] {
        a.resize(w, h).await?;
        let hidden = "!document.querySelector('[data-testid=aside-schedules]')?.getClientRects().length";
        let panel = of.contains("aside");
        if panel && a.eval::<bool>(hidden).await? {
            a.click("[data-testid=toggle-aside]").await?;
            a.wait("[data-testid=schedule-set]").await?;
            a.settled().await?;
        }
        if !panel && w < 900 {
            // On a phone the panel lies over the page.
            a.close_aside().await?;
        }
        a.eval::<bool>(&format!("(document.querySelector('{of}')?.scrollIntoView({{ block: 'center' }}), true)")).await?;
        a.settled().await?;
        let faults: String = a.eval(&look(of)).await?;
        if !faults.is_empty() {
            return Err(format!("{of} at {w} px: {faults}"));
        }
        if let Some(path) = crate::env::review_shot(&format!("{name}-{w}")) {
            a.screenshot(&path).await?;
        }
    }
    a.resize(1280, 800).await
}
