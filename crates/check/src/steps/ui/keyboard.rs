//! Where the focus goes (issue #315): one job done with the keyboard from sign-in to sign-out, with the focus checked after each step. Signing in
//! starts in the email box; after signing in, after a page change and after a save the focus is on the heading of the page; a list row is
//! named by its title and opens with Enter; a new item starts in its first field, and so does the blank form after "Save and add
//! another"; the quick look of a row takes the focus and Escape gives it back to the rows; signing out lands in the email box; a person who is
//! already in the password box when the sign-in page takes its focus stays there (issue #1698).
//!
//! The closest step is `keyboard` (`a11y.rs`), which Tabs through a list page to see that every stop shows the focus. It cannot be extended: it
//! runs beside other steps, in its own browser, and this one changes articles (and puts them back), so it runs on its own, in order.

use crate::driver::{noted, Admin};
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::{json, Value};

crate::steps::auto_step!("keyboard-focus", 93, |c, r| {
    keyboard(c.base, c.target, r).await;
});

const TESTID: &str = "(document.activeElement?.dataset?.testid || '')";
const HEADING: &str = "document.activeElement?.dataset?.testid === 'page-title'";
const IN_FORM: &str = "!!document.activeElement?.closest('[data-start=field]')";
const ON_GRID: &str = "document.activeElement?.getAttribute('role') === 'grid'";
const ON_ITEM: &str = "/^\\/admin\\/content\\/articles\\/\\d+$/.test(location.pathname)";
const ON_LIST: &str = "location.pathname === '/admin/content/articles'";

/// Wait until the focus is where it should be; the error says where it is.
async fn focus_on(a: &Admin, what: &str, cond: &str) -> Result<(), String> {
    if a.wait_until(&format!("the focus on {what}"), cond).await.is_ok() {
        return Ok(());
    }
    let at: String = a
        .eval("(() => { const e = document.activeElement; return e ? e.tagName + ' ' + (e.dataset.testid || e.id || '') : 'nothing'; })()")
        .await
        .unwrap_or_default();
    Err(format!("the focus is not on {what} but on {at}"))
}

/// Press Tab until `cond` holds (at most `limit` times); how many presses it took.
async fn tab_to(a: &Admin, what: &str, cond: &str, limit: u32) -> Result<u32, String> {
    for n in 1..=limit {
        a.press("Tab").await?;
        if a.eval::<bool>(cond).await? {
            return Ok(n);
        }
    }
    Err(format!("Tab did not reach {what} in {limit} presses"))
}

/// Sign in with the keyboard alone: the email box has the focus from the start.
async fn sign_in(a: &Admin) -> Result<(), String> {
    a.goto("/admin/").await?;
    a.wait("[data-testid=login-email]").await?;
    focus_on(a, "the email box of the sign-in page", &format!("{TESTID} === 'login-email'")).await?;
    a.insert_text("admin@example.com").await?;
    a.press("Tab").await?;
    focus_on(a, "the password box", &format!("{TESTID} === 'login-password'")).await?;
    a.insert_text(crate::password::demo()).await?;
    a.press("Enter").await?;
    a.wait("[data-testid=app-header]").await?;
    focus_on(a, "the heading of the first page", &format!("{HEADING} && document.activeElement.innerText === 'Articles'")).await
}

/// The list: a row is named by its title, and Enter opens it onto the heading of its page.
async fn open_row(a: &Admin) -> Result<u32, String> {
    a.wait("[data-testid=item-row]").await?;
    let named: String = a
        .eval("document.querySelector('[data-testid=item-row]').getAttribute('aria-label') || ''")
        .await?;
    if named.trim().is_empty() {
        return Err("a row of the list has no name".into());
    }
    let presses = tab_to(a, "the rows of the list", ON_GRID, 40).await?;
    a.press("ArrowDown").await?;
    a.press("Enter").await?;
    a.wait_until("the item page", ON_ITEM).await?;
    focus_on(a, "the heading of the item page", &format!("{HEADING} && document.activeElement.innerText.trim() !== ''")).await?;
    Ok(presses)
}

/// Move the focus to Save once it is on (issue #1084): a disabled button takes no focus, so wait for it to be enabled, focus it
/// again until it holds the focus, and only then let the caller press Enter.
async fn focus_save(a: &Admin) -> Result<(), String> {
    const SAVE: &str = "document.querySelector('[data-testid=save]')";
    a.wait_until("Save to be on", &format!("{SAVE} && !{SAVE}.disabled && {SAVE}.getAttribute('aria-disabled') !== 'true'")).await?;
    a.wait_until("the focus on Save", &format!("({SAVE}.focus(), document.activeElement === {SAVE})")).await
}

/// The item: a change is typed, saved with Ctrl+S (the focus stays in the box), then saved with Enter on Save (the focus is on the list).
async fn edit_and_save(a: &Admin) -> Result<(), String> {
    tab_to(a, "the title box", &format!("{TESTID} === 'field-title'"), 40).await?;
    a.insert_text(" (kb)").await?;
    a.eval::<bool>("(document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true, cancelable: true })), true)").await?;
    a.wait_toast("Article saved").await?;
    focus_on(a, "the title box after Ctrl+S", &format!("{TESTID} === 'field-title'")).await?;
    // The toast comes before the page has finished the save (it reloads the schema, then marks the form as saved). Wait until Save
    // is off, or " x" could be counted as already saved, or Save could still be on from " (kb)" and `focus_save` pass too early.
    a.wait_until(
        "Save to be off after the first save",
        "(() => { const s = document.querySelector('[data-testid=save]'); return !!s && (s.disabled || s.getAttribute('aria-disabled') === 'true'); })()",
    )
    .await?;
    // Another change, so that Save is on again.
    a.insert_text(" x").await?;
    focus_save(a).await?;
    a.press("Enter").await?;
    a.wait_until("the list", ON_LIST).await?;
    focus_on(a, "the heading of the list after Save", &format!("{HEADING} && document.activeElement.innerText === 'Articles'")).await
}

/// A new item starts in its first field, and so does the blank form after "Save and add another". Gives what the save menu needed
/// to open (issue #556).
async fn add_another(a: &Admin) -> Result<String, String> {
    a.goto("/admin/content/articles/new").await?;
    a.wait("[data-testid=field-title]").await?;
    focus_on(a, "the first field of the new item", IN_FORM).await?;
    a.type_into("[data-testid=field-title]", "Keyboard step").await?;
    a.set_value("[data-testid=field-slug]", "keyboard-step").await?;
    let menu = a.pick_from_menu("[data-testid=save-more]", "[data-testid=save-another]").await?;
    a.wait_toast("Article created").await?;
    focus_on(a, "the first field of the blank form", IN_FORM).await?;
    let blank: bool = a.eval("document.querySelector('[data-testid=field-title]').value === ''").await?;
    if blank {
        Ok(menu)
    } else {
        Err("the form after Save and add another is not blank".into())
    }
}

/// Space on a row opens its quick look and the focus goes into it; Escape closes it and the focus is back on the rows.
async fn quick_look(a: &Admin) -> Result<(), String> {
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    tab_to(a, "the rows of the list", ON_GRID, 40).await?;
    a.press("ArrowDown").await?;
    a.press("Space").await?;
    focus_on(a, "the quick look", "!!document.activeElement?.closest('[data-testid=app-aside]')").await?;
    a.press("Escape").await?;
    focus_on(a, "the rows after Escape", ON_GRID).await?;
    let closed: bool = a.eval("document.querySelector('[data-testid=app-aside]').hidden").await?;
    if closed {
        Ok(())
    } else {
        Err("Escape did not close the quick look".into())
    }
}

/// Sign out with Enter on the button: the sign-in page has the focus in its email box.
async fn sign_out(a: &Admin) -> Result<(), String> {
    a.eval::<bool>("(document.querySelector('[data-testid=sign-out]').focus(), true)").await?;
    a.press("Enter").await?;
    a.wait("[data-testid=login-email]").await?;
    focus_on(a, "the email box after signing out", &format!("{TESTID} === 'login-email'")).await
}

/// From now on the password box is focused the moment it is drawn, as a person does who knows where it is; `window.__early` says that it was.
const INTO_PASSWORD: &str = "(() => { const look = new MutationObserver(() => { const el = document.querySelector('[data-testid=login-password]'); \
    if (el) { look.disconnect(); el.focus(); window.__early = document.activeElement === el; } }); \
    look.observe(document.body, { childList: true, subtree: true }); return true; })()";

/// To the page for a forgotten password and back: the person is in the password box before the sign-in page takes the focus, and stays there.
async fn field_in_use(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=forgot-link]").await?;
    a.wait("[data-testid=forgot-email]").await?;
    focus_on(a, "the email box of the page for a forgotten password", &format!("{TESTID} === 'forgot-email'")).await?;
    a.eval::<bool>(INTO_PASSWORD).await?;
    a.click("[data-testid=back-to-sign-in]").await?;
    a.wait_until("the password box to be in use", "window.__early === true").await?;
    // The page takes the focus a moment after it is drawn; it has had its turn by then.
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    focus_on(a, "the password box a person already uses", &format!("{TESTID} === 'login-password'")).await
}

async fn flow(a: &Admin) -> Result<String, String> {
    sign_in(a).await.map_err(|e| format!("sign-in: {e}"))?;
    let presses = open_row(a).await.map_err(|e| format!("the list and Enter: {e}"))?;
    edit_and_save(a).await.map_err(|e| format!("edit and save: {e}"))?;
    let menu = add_another(a).await.map_err(|e| format!("save and add another: {e}"))?;
    quick_look(a).await.map_err(|e| format!("the quick look: {e}"))?;
    sign_out(a).await.map_err(|e| format!("sign-out: {e}"))?;
    field_in_use(a).await.map_err(|e| format!("a field in use on the sign-in page: {e}"))?;
    Ok(format!("sign-in, the list (Tab reached the rows in {presses} presses), Enter on a row, edit, Ctrl+S, Save, Save and add another, the quick look and sign-out were done with the keyboard, with the focus on the heading, the first field or the quick look after each, and a field in use on the sign-in page kept it{}", noted(&[menu])))
}

/// Put back what the step changed: the title of the first article and the articles it made.
async fn restore(t: &Target, token: &str, title: &Value) {
    let put = Request::new("PATCH", "/items/articles/1").token(Some(token)).body(json!({ "title": title }));
    t.call(put).await;
    let made = Request::new("GET", "/items/articles?fields=id&filter[title][_starts_with]=Keyboard").token(Some(token));
    for item in t.call(made).await.data().as_array().cloned().unwrap_or_default() {
        t.call(Request::new("DELETE", &format!("/items/articles/{}", item["id"])).token(Some(token))).await;
    }
}

pub(crate) async fn keyboard(base: &str, t: &Target, r: &mut Report) {
    let Some(token) = t.login("admin@example.com", crate::password::demo()).await else {
        r.record("keyboard-focus", false, "no administrator token");
        return;
    };
    let title = t.call(Request::new("GET", "/items/articles/1?fields=title").token(Some(&token))).await.data()["title"].clone();
    let result = match Admin::open_sized(base, 1440, 900, false).await {
        Ok(a) => {
            let done = flow(&a).await;
            let at = a.path().await;
            a.close().await;
            done.map_err(|e| format!("{e} (at {at})"))
        }
        Err(e) => Err(e),
    };
    restore(t, &token, &title).await;
    match result {
        Ok(d) => r.record("keyboard-focus", true, d),
        Err(e) => r.record("keyboard-focus", false, e),
    }
}
