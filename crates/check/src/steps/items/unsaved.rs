//! Unsaved changes in the item form (issue #255): leaving with changes asks "Discard your changes?" (a sidebar link, Cancel, and the
//! browser's own question when the tab closes) and a form without changes leaves at once; Cancel on the question keeps the edit; Ctrl+S
//! saves and stays; Save offers "Save and stay" and "Save and add another"; the action bar stays at the top while the form scrolls.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::{json, Value};

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("unsaved-changes", 397)];

const ARTICLE: &str = "/admin/content/articles/1";
const TITLE: &str = "[data-testid=field-title]";
const MODAL: &str = "[data-testid=confirm-modal]";

/// What the title box holds.
const HELD: &str = "(document.querySelector('[data-testid=field-title]')?.value ?? '')";

async fn open(a: &Admin, path: &str) -> Result<(), String> {
    a.goto(path).await?;
    a.wait_until(
        "the title",
        &format!("{HELD} !== '' || location.pathname.endsWith('/new')"),
    )
    .await?;
    a.wait(TITLE).await
}

async fn at(a: &Admin, path: &str) -> Result<(), String> {
    a.wait_until(path, &format!("location.pathname === {path:?}"))
        .await
}

/// The browser's own question when the page goes away: a form with nothing changed does not raise it; one with a change does, and the
/// driver answers it through the DevTools protocol (so it is never drawn on a screen) and the page leaves.
async fn closing_tab(a: &Admin) -> Result<String, String> {
    open(a, ARTICLE).await?;
    a.take_dialogs().await;
    a.goto("/admin/content/authors")
        .await
        .map_err(|e| format!("clean: {e}"))?;
    let clean = a.take_dialogs().await;
    if !clean.is_empty() {
        return Err(format!("a form with nothing changed raised {clean:?}"));
    }
    open(a, ARTICLE).await?;
    a.type_into(TITLE, " tab").await?;
    a.goto("/admin/content/authors")
        .await
        .map_err(|e| format!("dirty: {e}"))?;
    let asked = a.take_dialogs().await;
    let path: String = a.eval("location.pathname").await?;
    if asked.len() != 1 || asked[0].0 != "native" || path != "/admin/content/authors" {
        return Err(format!(
            "leaving with a change raised {asked:?} and ended at {path}"
        ));
    }
    // The dialogs a page can replace open nothing: they are noted, and the page gets the answer of a person who said no.
    let said: String = a
        .eval("(() => { alert('a'); return String(confirm('b')) + String(prompt('c')); })()")
        .await?;
    let noted = a.take_dialogs().await;
    let want: Vec<(String, String)> = [("alert", "a"), ("confirm", "b"), ("prompt", "c")]
        .iter()
        .map(|(k, m)| (k.to_string(), m.to_string()))
        .collect();
    if said != "falsenull" || noted != want {
        return Err(format!(
            "alert, confirm and prompt gave {said:?} and were noted as {noted:?}"
        ));
    }
    Ok("leaving the page with a change raised the browser's own question once (answered by the driver, never shown), a clean form raised none, and alert, confirm and prompt open nothing and are noted".into())
}

/// A form with nothing changed leaves at once; one with a change asks, keeps the edit on Cancel and drops it on Discard.
async fn asking(a: &Admin) -> Result<String, String> {
    open(a, ARTICLE).await?;
    a.click("[data-testid=nav-authors]").await?;
    at(a, "/admin/content/authors").await?;
    if a.count(MODAL).await != 0 {
        return Err("a form with nothing changed asked a question".into());
    }
    open(a, ARTICLE).await?;
    a.type_into(TITLE, " edited").await?;
    a.click("[data-testid=nav-authors]").await?;
    a.wait(MODAL).await?;
    let said = a.text(MODAL).await?;
    if !said.contains("Discard your changes?")
        || a.eval::<String>("location.pathname").await? != ARTICLE
    {
        return Err(format!("the question is {said:?} and the page left"));
    }
    a.click("[data-testid=confirm-no]").await?;
    a.wait_until(
        "the question to close",
        &format!("!document.querySelector({MODAL:?})"),
    )
    .await?;
    let kept: String = a.eval(HELD).await?;
    if !kept.contains("edited") {
        return Err(format!("Cancel did not keep the edit: {kept:?}"));
    }
    a.click("[data-testid=breadcrumbs] a").await?;
    a.wait(MODAL).await?;
    a.click("[data-testid=confirm-yes]").await?;
    at(a, "/admin/content/articles").await?;
    open(a, ARTICLE).await?;
    let back: String = a.eval(HELD).await?;
    if back.contains("edited") {
        return Err(format!("Discard kept the edit: {back:?}"));
    }
    cancel_new(a).await?;
    Ok("a form with nothing changed leaves at once; with a change a sidebar link and the breadcrumb ask first; Cancel on the question keeps the edit and Discard drops it; the Cancel button of a new article asks the same question and leaves a clean form at once".into())
}

/// The Cancel button of a new item (it has no breadcrumb as its only way back): a clean form leaves at once; one with a change asks, keeps
/// the typed text on "Cancel" of the question and leaves on "Discard".
async fn cancel_new(a: &Admin) -> Result<(), String> {
    const NEW: &str = "/admin/content/articles/new";
    open(a, NEW).await?;
    a.click("[data-testid=cancel-item]").await?;
    at(a, "/admin/content/articles").await?;
    if a.count(MODAL).await != 0 {
        return Err("Cancel on a new article with nothing typed asked a question".into());
    }
    open(a, NEW).await?;
    a.type_into(TITLE, "Cancelled draft").await?;
    a.click("[data-testid=cancel-item]").await?;
    a.wait(MODAL).await?;
    let said = a.text(MODAL).await?;
    if !said.contains("Discard your changes?") || a.eval::<String>("location.pathname").await? != NEW {
        return Err(format!("Cancel on a new article with text typed gave {said:?} and the page left"));
    }
    a.click("[data-testid=confirm-no]").await?;
    a.wait_until("the question to close", &format!("!document.querySelector({MODAL:?})")).await?;
    let kept: String = a.eval(HELD).await?;
    if kept != "Cancelled draft" {
        return Err(format!("Cancel on the question did not keep the typed text: {kept:?}"));
    }
    a.click("[data-testid=cancel-item]").await?;
    a.wait(MODAL).await?;
    a.click("[data-testid=confirm-yes]").await?;
    at(a, "/admin/content/articles").await
}

/// [`stays_on_top`] in a low window: the form of a short article is hardly taller than the usual one, so it could not scroll far enough
/// for the bar to reach the top.
async fn sticky(a: &Admin) -> Result<String, String> {
    a.resize(1280, 500).await?;
    let said = stays_on_top(a).await;
    a.clear_size().await?;
    said
}

/// The action bar sits at the top of the page area while the form scrolls away under it.
async fn stays_on_top(a: &Admin) -> Result<String, String> {
    open(a, ARTICLE).await?;
    a.eval::<bool>(
        "(() => { document.querySelector('.main').scrollTop = 100000; return true; })()",
    )
    .await?;
    let (scrolled, gap): (f64, f64) = a
        .eval::<Vec<f64>>("(() => { const m = document.querySelector('.main'), b = document.querySelector('[data-testid=action-bar]'); return [m.scrollTop, b.getBoundingClientRect().top - m.getBoundingClientRect().top]; })()")
        .await
        .map(|v| (v[0], v[1]))?;
    if scrolled < 20.0 || !(-1.0..=4.0).contains(&gap) {
        return Err(format!(
            "after scrolling {scrolled}px the action bar is {gap}px from the top"
        ));
    }
    // A field that scrolls into view from above stops below the bar, not under it (a click on it would hit the bar).
    let clear: f64 = a
        .eval("(() => { const t = document.querySelector('[data-testid=field-title]'); t.scrollIntoView({ block: 'nearest' }); return t.getBoundingClientRect().top - document.querySelector('[data-testid=action-bar]').getBoundingClientRect().bottom; })()")
        .await?;
    if clear < 0.0 {
        return Err(format!(
            "a field scrolled into view is {:.0}px under the action bar",
            -clear
        ));
    }
    Ok(format!(
        "after scrolling the form {scrolled:.0}px the action bar is still at the top, and a field scrolled into view stops {clear:.0}px below it"
    ))
}

/// Ctrl+S saves and stays, with the change in the API and nothing left to discard.
async fn ctrl_s(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    open(a, ARTICLE).await?;
    let before: String = a.eval(HELD).await?;
    a.type_into(TITLE, " v2").await?;
    let taken: bool = a
        .eval("(() => { const e = new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true, cancelable: true }); (document.activeElement || document.body).dispatchEvent(e); return e.defaultPrevented; })()")
        .await?;
    a.wait_toast("Article saved").await?;
    let held = t
        .call(Request::new("GET", "/items/articles/1?fields=title").token(Some(token)))
        .await;
    let stored = held.data()["title"].as_str().unwrap_or("").to_string();
    let path: String = a.eval("location.pathname").await?;
    let restored = t
        .call(
            Request::new("PATCH", "/items/articles/1")
                .token(Some(token))
                .body(json!({"title": before})),
        )
        .await;
    if !taken
        || !stored.contains("v2")
        || stored == before
        || path != ARTICLE
        || restored.status >= 300
    {
        return Err(format!(
            "Ctrl+S: taken {taken}, the API holds {stored:?}, at {path}"
        ));
    }
    Ok("Ctrl+S saved the change and stayed on the form (the API holds it)".into())
}

/// "Save and stay" makes the item and opens it; "Save and add another" saves and gives a blank form.
async fn menu(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/content/articles/new").await?;
    a.wait(TITLE).await?;
    a.type_into(TITLE, "Stay one").await?;
    a.set_value("[data-testid=field-slug]", "stay-one").await?;
    let stay = a.pick_from_menu("[data-testid=save-more]", "[data-testid=save-stay]").await?;
    a.wait_until(
        "the item",
        "/\\/admin\\/content\\/articles\\/\\d+$/.test(location.pathname)",
    )
    .await?;
    a.wait_until("the saved title", &format!("{HELD} === 'Stay one'"))
        .await?;
    a.type_into(TITLE, " and more").await?;
    let another = a.pick_from_menu("[data-testid=save-more]", "[data-testid=save-another]").await?;
    at(a, "/admin/content/articles/new").await?;
    a.wait_until("a blank form", &format!("{HELD} === ''"))
        .await?;
    let all = t
        .call(
            Request::new(
                "GET",
                "/items/articles?filter[title][_starts_with]=Stay one&fields=id,title",
            )
            .token(Some(token)),
        )
        .await;
    let rows: Vec<Value> = all.data().as_array().cloned().unwrap_or_default();
    for r in &rows {
        t.call(Request::new("DELETE", &format!("/items/articles/{}", r["id"])).token(Some(token)))
            .await;
    }
    let titles: Vec<&str> = rows.iter().filter_map(|r| r["title"].as_str()).collect();
    if titles != ["Stay one and more"] {
        return Err(format!("the API holds {titles:?}"));
    }
    let menus = crate::driver::noted(&[stay, another]);
    Ok(format!("Save and stay made the item and opened it; Save and add another saved \"Stay one and more\" and gave a blank form{menus}"))
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let one = asking(a).await?;
    let token = t.admin_token().await?;
    let two = format!("{}; {}", closing_tab(a).await?, sticky(a).await?);
    let three = ctrl_s(a, t, &token).await?;
    let four = menu(a, t, &token).await?;
    Ok(format!("{one}; {two}; {three}; {four}"))
}

pub(crate) async fn unsaved_changes(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("unsaved-changes", true, d),
        Err(e) => r.record(
            "unsaved-changes",
            false,
            format!("{e} (at {})", a.path().await),
        ),
    }
}
