//! The article form and its save flow (issue #317), as a writer uses it (the demo's Author role, who may only save articles of their own):
//! a new article starts with its writer in the Author field; with no author the save says that the Author is needed, at the field; the
//! counter (Views) cannot be typed in; the publish date is filled in when the status becomes published, and only then; the title shows
//! "Not saved yet", "1 unsaved change" or "Saved" and its heading follows a save; and the save menu says in words what each action does,
//! without the word "draft" next to a status that says published.

use crate::driver::{noted, Admin};
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::Value;

crate::steps::auto_step!("article-form", 399, |c, r| {
    article_form(c.base, c.target, r).await;
});

const NEW: &str = "/admin/content/articles/new";
const STATE: &str = "document.querySelector('[data-testid=save-state]')?.innerText.trim() || ''";
const UNSAVED: &str = "document.querySelector('[data-testid=save-state]')?.innerText.trim() || ''";
const HEADING: &str = "document.querySelector('[data-testid=page-title]')?.innerText.trim() || ''";
/// What the form shows when its save menu does not open (issue #556): the state chip, the title and slug, Save, and the focus.
const FORM_STATE: &str = "(() => { const q = (s) => document.querySelector(s); const v = (s) => q(s)?.value ?? 'none'; \
    const save = q('[data-testid=save]'); return `chip ${JSON.stringify(q('[data-testid=save-state]')?.innerText || '')}, title \
    ${JSON.stringify(v('[data-testid=field-title]'))}, slug ${JSON.stringify(v('[data-testid=field-slug]'))}, save \
    ${save ? JSON.stringify(save.innerText) + (save.disabled ? ' disabled' : ' enabled') : 'none'}, focus on \
    ${document.activeElement?.dataset?.testid || document.activeElement?.tagName}, discard ${q('[data-testid=discard-changes]')?.disabled}; \
    calls in the last 12 s (ms before now): ${performance.getEntriesByType('resource').filter((e) => e.name.includes('/api/') || \
    e.name.includes('/items/') || e.name.includes('/auth/') || e.name.includes('/users/')).filter((e) => performance.now() - e.startTime < 12000) \
    .map((e) => e.name.replace(location.origin, '') + ' ' + Math.round(performance.now() - e.startTime)).join(', ')}`; })()";

async fn said_is(a: &Admin, what: &str, js: &str, want: &str) -> Result<(), String> {
    a.wait_until(what, &format!("{js} === {want:?}")).await
}

/// The name of the author item that belongs to the signed-in writer, by the API.
async fn own_name(t: &Target, token: &str) -> Result<String, String> {
    let me = t.call(Request::new("GET", "/users/me").token(Some(token))).await;
    let id = me.data()["id"].as_str().unwrap_or_default().to_string();
    let authors = t.call(Request::new("GET", "/items/authors?fields=name,user_id").token(Some(token))).await;
    authors
        .data()
        .as_array()
        .and_then(|list| list.iter().find(|a| a["user_id"] == id.as_str()))
        .and_then(|a| a["name"].as_str().map(String::from))
        .ok_or_else(|| "the writer has no author of their own".to_string())
}

/// A new article starts with its writer and offers them first; the counter is read-only; the title says the item is not saved yet.
async fn start(a: &Admin, writer: &str) -> Result<(), String> {
    a.goto(NEW).await?;
    a.wait("[data-testid=field-title]").await?;
    a.wait_until(
        "the writer in the Author field",
        &format!("document.querySelector('[data-testid=field-author]')?.innerText.includes({writer:?})"),
    )
    .await?;
    let locked: bool = a
        .eval("(() => { const e = document.querySelector('[data-testid=field-views]'); return !!e && !e.querySelector('input, select, textarea') && !!e.querySelector('[data-testid=field-views-value]'); })()")
        .await?;
    if !locked {
        return Err("Views is not shown as text in the details (it can be typed in)".into());
    }
    said_is(a, "the state of a new article", STATE, "Not saved yet").await?;
    a.click("[data-testid=field-author]").await?;
    a.wait(".popover [role=option]").await?;
    let first: String = a
        .eval("[...document.querySelectorAll('.popover [role=option]')].find(o => o.dataset.value !== '')?.innerText || ''")
        .await?;
    a.press("Escape").await?;
    if !first.contains(writer) {
        return Err(format!("the list offers {first:?} first, not the writer {writer:?}"));
    }
    Ok(())
}

/// With no author the save does not go through and says, at the Author field, that it is needed.
async fn no_author(a: &Admin) -> Result<(), String> {
    // The author is emptied with the button of the box.
    a.click("[data-testid=field-author-clear]").await?;
    a.wait_until("the Author box to be empty", "!document.querySelector('[data-testid=field-author-clear]')").await?;
    a.type_into("[data-testid=field-title]", "Form step").await?;
    a.set_value("[data-testid=field-slug]", "form-step").await?;
    a.click("[data-testid=save]").await?;
    a.wait_until(
        "the message at the Author field",
        "(document.querySelector('[data-testid=field-author-error]')?.innerText || '').includes('Author is needed')",
    )
    .await
}

/// The status becomes published: the save menu says what each action does, Save and stay makes the article, and the heading and the state follow.
/// Gives what its two openings of the save menu needed, when more than one press (issue #556).
async fn publish(a: &Admin, t: &Target, token: &str, writer: &str) -> Result<String, String> {
    a.choose("[data-testid=field-author]", "1").await?;
    a.wait_until(
        "the writer picked again",
        &format!("document.querySelector('[data-testid=field-author]')?.innerText.includes({writer:?})"),
    )
    .await?;
    a.choose("[data-testid=field-status]", "published").await?;
    a.wait_until("the note of a changed new article", &format!("{UNSAVED}.includes('unsaved change')")).await?;
    // Room for the calls of the save and after it, for the report of a menu that does not open (issue #556).
    let _ = a.eval::<bool>("(performance.clearResourceTimings(), performance.setResourceTimingBufferSize(1000), true)").await;
    let read = a.open_menu("[data-testid=save-more]", "[data-testid=save-menu-list]").await?;
    let items: Vec<(String, String)> = a
        .eval("[...document.querySelectorAll('[data-testid=save-menu-list] .menu-item')].map(i => [i.querySelector('.menu-title')?.innerText || '', i.querySelector('.menu-hint')?.innerText || ''])")
        .await?;
    if items.len() < 2 || items.iter().any(|(title, hint)| title.is_empty() || hint.is_empty()) {
        return Err(format!("the save menu has actions without words: {items:?}"));
    }
    // The page is not drawn anew at the address of the new article and does not read it again (issue #802): text typed right after
    // the save stays. The title box is marked, and the same box is there after the save.
    a.eval::<bool>("(document.querySelector('[data-testid=field-title]').dataset.kept = '1') === '1'").await?;
    // The entry is clicked only while the list is shown; a list that went since it was read is opened again (issue #556).
    let stay = a.pick_from_menu("[data-testid=save-more]", "[data-testid=save-menu-list] [data-testid=save-stay]").await?;
    a.wait_toast("Article created").await?;
    said_is(a, "the state after the save", STATE, "Saved").await?;
    a.wait_until("the address of the new article", "/\\/admin\\/content\\/articles\\/\\d+$/.test(location.pathname)").await?;
    let kept: bool = a.eval("document.querySelector('[data-testid=field-title]')?.dataset.kept === '1'").await?;
    if !kept {
        return Err("the page was drawn anew after Save and stay: text typed right after the save could be lost".into());
    }
    let made = t
        .call(Request::new("GET", "/items/articles?fields=id,published_on,status&filter[slug][_starts_with]=form-step").token(Some(token)))
        .await;
    let row = made.data().get(0).cloned().unwrap_or(Value::Null);
    if row["status"] != "published" || row["published_on"].is_null() {
        return Err(format!("the saved article is {row}: the publish date was not filled in"));
    }
    Ok(noted(&[read, stay]))
}

/// The menu of a saved article offers a way to keep changes aside without a title that contradicts the status; a save changes the heading.
/// The menu's half is only enabled with a change to save (issue #363), so the change comes first and the menu is opened after it.
/// Gives what opening the menu needed, when more than one press (issue #556).
async fn after(a: &Admin) -> Result<String, String> {
    a.type_into("[data-testid=field-title]", " 2").await?;
    a.wait_until("the note of a changed article", &format!("{UNSAVED}.includes('unsaved change')")).await?;
    let first = match a.open_menu("[data-testid=save-more]", "[data-testid=save-draft]").await {
        Ok(note) => note,
        Err(e) => return Err(format!("{e}; the form then: {}", a.eval::<String>(FORM_STATE).await.unwrap_or_default())),
    };
    let title: String = a
        .eval("document.querySelector('[data-testid=save-draft] .menu-title').innerText")
        .await?;
    if title.to_lowercase().contains("draft") {
        return Err(format!("the menu says {title:?} next to the status Published"));
    }
    // The menu is shut again (Escape, or the button that opened it).
    a.press("Escape").await?;
    if a.count("[data-testid=save-draft]").await > 0 {
        a.click("[data-testid=save-more]").await?;
    }
    a.wait_until("the menu to close", "!document.querySelector('[data-testid=save-draft]')").await?;
    let second = a.pick_from_menu("[data-testid=save-more]", "[data-testid=save-stay]").await?;
    a.wait_toast("Article saved").await?;
    said_is(a, "the state after the second save", STATE, "Saved").await?;
    said_is(a, "the heading after the save", HEADING, "Form step 2").await?;
    Ok(noted(&[first, second]))
}

async fn flow(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    let writer = own_name(t, token).await?;
    start(a, &writer).await.map_err(|e| format!("the new article: {e}"))?;
    no_author(a).await.map_err(|e| format!("no author: {e}"))?;
    let published = publish(a, t, token, &writer).await.map_err(|e| format!("publishing: {e}"))?;
    let menu = after(a).await.map_err(|e| format!("after the save: {e}"))?;
    Ok(format!("a new article started with its writer (offered first), Views was read-only, a save with no author said \"Author is needed\" at the field, the publish date was filled in when the status became published, the title said Not saved yet, 1 unsaved change and Saved and its heading followed the save, and the save menu said what each action does{published}{menu}"))
}

/// Take away the articles the step made (the admin may delete them).
async fn clean_up(t: &Target) {
    let Some(admin) = t.login("admin@example.com", crate::password::demo()).await else {
        return;
    };
    let made = Request::new("GET", "/items/articles?fields=id&filter[slug][_starts_with]=form-step").token(Some(&admin));
    for item in t.call(made).await.data().as_array().cloned().unwrap_or_default() {
        t.call(Request::new("DELETE", &format!("/items/articles/{}", item["id"])).token(Some(&admin))).await;
    }
}

pub(crate) async fn article_form(base: &str, t: &Target, r: &mut Report) {
    let Some(token) = t.login("author@example.com", crate::password::demo()).await else {
        r.record("article-form", false, "the demo writer cannot sign in");
        return;
    };
    let result = match Admin::open_sized(base, 1440, 900, false).await {
        Ok(a) => {
            let done = async {
                a.goto("/admin/").await?;
                a.sign_in("author@example.com", crate::password::demo()).await?;
                flow(&a, t, &token).await
            }
            .await;
            let at = a.path().await;
            a.close().await;
            done.map_err(|e| format!("{e} (at {at})"))
        }
        Err(e) => Err(e),
    };
    clean_up(t).await;
    match result {
        Ok(d) => r.record("article-form", true, d),
        Err(e) => r.record("article-form", false, e),
    }
}
