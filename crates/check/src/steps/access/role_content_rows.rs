//! An item a row policy lets the person read and not change (issue #555). The demo author may change articles, but only their own:
//! article 2 is a published article of another author. On it the page draws no Save, Discard or Delete, shows the read-only notice, and
//! Ctrl+S sends nothing, and the page asks for nothing the server refuses (issue #1554); on the author's own article 1 Save is there and the notice is not. The server says so in the read of the item
//! (`rights=update,delete`), which this step checks too, so the page and the server cannot disagree.
//!
//! The closest step is `role-content` (`role_content.rs`), which checks the author's read-only pages; it is at 272 lines and these checks
//! would take it past 300, so this is a step of its own that reuses its sign-in, its list of write controls and its Ctrl+S check.
//!
//! With `HEADLA_CHECK_SHOTS` set it takes the author's view of article 2, light, at 1440 and 390 px.

use super::role_content::{drawn, shortcut, WRITES};
use crate::driver::Admin;
use crate::target::{Request, Target};

crate::steps::auto_step!("role-content-rows", 94, |c, r| {
    let began = std::time::Instant::now();
    let limit = std::time::Duration::from_secs(240);
    match tokio::time::timeout(limit, run(c.target, c.base)).await {
        Ok(Ok(d)) => r.record_timed("role-content-rows", true, d, began.elapsed()),
        Ok(Err(e)) => r.record_timed("role-content-rows", false, e, began.elapsed()),
        Err(_) => r.record_timed("role-content-rows", false, "timed out".to_string(), began.elapsed()),
    }
});

/// The published article of another author, and the author's own article (the demo content).
const THEIRS: &str = "/items/articles/2";
const MINE: &str = "/items/articles/1";

/// What the server says the author may do with `path`.
async fn server_rights(t: &Target, tok: Option<&str>, path: &str) -> Result<serde_json::Value, String> {
    let r = t.call(Request::new("GET", &format!("{path}?rights=update,delete")).token(tok)).await;
    if r.status != 200 {
        return Err(format!("the author's read of {path}: {} {}", r.status, r.text));
    }
    let body: serde_json::Value = serde_json::from_str(&r.text).map_err(|e| e.to_string())?;
    Ok(body["rights"].clone())
}

/// The server: the author may not change article 2 and may change article 1; neither may be deleted (no delete grant).
async fn server(t: &Target) -> Result<(), String> {
    let author = t.login("author@example.com", crate::password::demo()).await;
    let (theirs, mine) = (server_rights(t, author.as_deref(), THEIRS).await?, server_rights(t, author.as_deref(), MINE).await?);
    let closed = serde_json::json!({"update": false, "delete": false});
    let open = serde_json::json!({"update": true, "delete": false});
    if theirs != closed || mine != open {
        return Err(format!("the server's rights of the author: article 2 {theirs}, article 1 {mine}"));
    }
    Ok(())
}

/// The author's page of article 2: read-only, with the notice, and Ctrl+S sends nothing.
async fn closed(a: &Admin) -> Result<(), String> {
    a.goto("/admin/content/articles/2").await?;
    a.wait("[data-testid=item-read-only]").await?;
    a.settled().await?;
    let shown = drawn(a, &WRITES).await;
    let locked: bool = a.eval("!!document.querySelector('fieldset.item-card')?.disabled").await?;
    // The Body the person may only read shows its text drawn (a heading, no "#" or "**" marks) and has no tabs.
    let body: String = a
        .eval("(() => { const p = document.querySelector('[data-testid=field-body-value] .md-view'); const tabs = !!document.querySelector('[data-testid=field-body-tabs]'); return JSON.stringify({ shown: !!p && p.checkVisibility(), marks: /(^|\\s)#|\\*\\*/.test(p?.innerText || ''), tabs }); })()")
        .await?;
    if body != r#"{"shown":true,"marks":false,"tabs":false}"# {
        return Err(format!("the read-only Body does not show drawn text without tabs: {body}"));
    }
    if !shown.is_empty() || !locked {
        return Err(format!("the author's view of an article of someone else draws {shown:?}, fields disabled {locked}"));
    }
    shortcut(a).await?;
    whole_on_a_phone(a).await
}

/// At 390 px the title of the page and the Title field show the whole name of the article (review of #555): the heading wraps onto at
/// most three lines, and a field the person may only read wraps its text instead of cutting it at the edge of the box.
const WHOLE: &str = "(() => { const cut = e => !e ? 'missing' : (e.scrollWidth > e.clientWidth + 1 || e.scrollHeight > e.clientHeight + 1) ? 'cut' : ''; \
    const h = document.querySelector('[data-testid=page-title]'), f = document.querySelector('[data-testid=field-title]'); \
    const lines = h ? Math.round(h.getBoundingClientRect().height / parseFloat(getComputedStyle(h).lineHeight)) : 0; \
    return JSON.stringify({ title: cut(h), field: cut(f), lines }); })()";

async fn whole_on_a_phone(a: &Admin) -> Result<(), String> {
    a.resize(390, 844).await?;
    a.wait_until("the layout", "window.innerWidth === 390").await?;
    a.settled().await?;
    let seen: String = a.eval(WHOLE).await?;
    a.resize(1280, 800).await?;
    let v: serde_json::Value = serde_json::from_str(&seen).map_err(|e| format!("{e}: {seen}"))?;
    if v["title"] != "" || v["field"] != "" || v["lines"].as_u64().is_none_or(|n| n > 3) {
        return Err(format!("at 390 px the title or the Title field of the article is cut off: {seen}"));
    }
    Ok(())
}

/// The author's own article 1: Save is there and no notice.
async fn own(a: &Admin) -> Result<(), String> {
    a.goto("/admin/content/articles/1").await?;
    a.wait("[data-testid=save]").await?;
    a.settled().await?;
    let shown = drawn(a, &["save", "discard-changes", "item-read-only", "delete-item"]).await;
    if shown != ["save", "discard-changes"] {
        return Err(format!("the author's own article draws {shown:?}"));
    }
    Ok(())
}

/// The values of article 2 that the author may only read: each in its box with a lock mark, none as JSON or as the server writes a time, and
/// the layout rules (`text`) find nothing on the form (issue #995). The closest check is `closed` above; it looks at the controls, this at the values.
const VALUES: &str = "(() => { const v = [...document.querySelectorAll('.read-value-text')]; if (!v.length) return ['no value is shown only to be read']; \
    const out = v.filter(e => !e.querySelector('.read-lock')).map(e => 'no lock mark on ' + e.innerText); \
    out.push(...v.filter(e => /^\\s*[\\[{]/.test(e.innerText) || /\\d{4}-\\d\\d-\\d\\dT\\d/.test(e.innerText)).map(e => 'a value shown as data: ' + e.innerText)); \
    return out; })()";

/// Article 2, read only: the values read as words.
async fn values(a: &Admin) -> Result<(), String> {
    a.goto("/admin/content/articles/2").await?;
    a.wait("[data-testid=item-read-only]").await?;
    a.settled().await?;
    let mut faults: Vec<String> = a.eval(VALUES).await?;
    let all: Vec<String> = a.eval(&crate::steps::ui::faults::audit::script()).await?;
    faults.extend(all.into_iter().filter(|f| f.starts_with("text:")));
    if faults.is_empty() { Ok(()) } else { Err(format!("the read-only article 2: {}", faults.join("; "))) }
}

/// The read-only page at `path` (none: the page that is open, as it is), light, at 1440 and 390 px, as `name` (only when the run asks for pictures).
pub(super) async fn pictures(a: &Admin, name: &str, path: Option<&str>) -> Result<(), String> {
    for (w, h) in [(1440, 900), (390, 844)] {
        let Some(file) = crate::env::review_shot(&format!("{name}-light-{w}")) else {
            return Ok(());
        };
        a.set_media(false, true).await?;
        a.resize(w, h).await?;
        if let Some(path) = path {
            a.goto(path).await?;
        }
        a.wait("[data-testid=item-read-only]").await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        a.mouse_away().await?;
        a.settled().await?;
        a.screenshot(&file).await?;
    }
    Ok(())
}

/// The author's pages, in a browser that is closed whatever happened.
async fn browser(base: &str) -> Result<(), String> {
    let a = super::role_areas::sign_in(base, "author").await?;
    let result = async {
        closed(&a).await?;
        own(&a).await?;
        values(&a).await?;
        pictures(&a, "author-row-closed", Some("/admin/content/articles/2")).await?;
        a.resize(1280, 800).await?;
        // The collection allows the change and the row policy closes it, so the page has to go by the rights on the item (issue #1554).
        super::role_content_history::nothing_refused(&a, "/admin/content/articles/2").await
    }
    .await;
    a.close().await;
    result
}

async fn run(t: &Target, base: &str) -> Result<String, String> {
    server(t).await?;
    browser(base).await?;
    Ok("the server says the author may change only their own article; on a published article of someone else the page draws no Save, Discard or Delete, shows the read-only notice, Ctrl+S sends nothing and no request is refused; the author's own article has Save".into())
}
