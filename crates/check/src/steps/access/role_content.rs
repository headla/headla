//! The content pages show only what the person may do (issue #545). The closest step is `role-areas` (`role_areas.rs`), which signs in
//! as the same people; it checks the navigation and the closed addresses, and with these checks it would pass 300 lines, so this is a file
//! of its own that reuses its sign-in.
//!
//! * **author on `authors`** (may only read): the list has no "New" button and no selection boxes, and says it is read-only; its Filter
//!   and Columns buttons have one size and weight of type; an item has every field disabled, no required star, no Save, Delete, Discard
//!   or Cancel, no chip, a "View" crumb and the notice, and its panel names the collection "Authors"; Ctrl+S on it sends nothing and
//!   shows no error, even with a field changed by hand; with a draft and versions (`role_content_history.rs`) the server refuses the
//!   author its history and the page draws none of it: no draft notice, versions, scheduled changes, draft buttons or Restore;
//! * **author on `site_settings`** (the one item, read only): the notice and no Save;
//! * **author on `articles`** (may add and change, not delete): "New" is there, the bulk delete is not, and no notice;
//! * **admin**: "New", the bulk delete, Save and Delete are there and no notice, and the compare of a version has Restore and the draft its
//!   buttons, so the checks above cannot pass on a page that hides all.
//!
//! With `HEADLA_CHECK_SHOTS` set it takes the author's list, item, item with its panel and the version compare, light, at 1440 and 390 px.
//! The server shows versions only to a person who may change the item, so the author's compare is the place where the versions and their
//! compare open for an editor: the panel's history, scrolled into view, saying it is not available.

use crate::driver::Admin;

// The step this file defines: it opens its own browsers, so no list names it (issue #295).
crate::steps::auto_step!("role-content", 94, |c, r| {
    let began = std::time::Instant::now();
    let limit = std::time::Duration::from_secs(300);
    // The clean-up stands outside the timed part, so a timeout that drops `run` still puts the item back (issue #546).
    let clean = super::role_content_history::clean(c.target);
    match crate::wait::then_clean(limit, run(c.target, c.base), clean).await {
        Ok(d) => r.record_timed("role-content", true, d, began.elapsed()),
        Err(e) => r.record_timed("role-content", false, e, began.elapsed()),
    }
});

/// The controls that change items, as their test ids: none of them is drawn for a person who may only read.
pub(super) const WRITES: [&str; 7] = ["new-item", "save", "save-more", "delete-item", "discard-changes", "discard-changes-phone", "cancel-item"];

/// How many of `ids` the page draws, by test id (shared with `role_content_history.rs`).
pub(super) async fn drawn(a: &Admin, ids: &[&str]) -> Vec<String> {
    let mut out = vec![];
    for id in ids {
        if a.count(&format!("[data-testid={id}]")).await > 0 {
            out.push((*id).to_string());
        }
    }
    out
}

/// What a list offers: "New", the bulk delete, the read-only notice and the selection boxes.
#[derive(Debug, PartialEq)]
struct ListLook {
    new: bool,
    delete: bool,
    notice: bool,
    select: bool,
}

/// The size and weight of the type of the Filter and the Columns buttons: one look for the two (issue #545 review).
const TOOL_TYPE: &str = "(() => { const f = (s) => { const e = document.querySelector(s); if (!e) return s + ' missing'; const c = getComputedStyle(e); return c.fontSize + ' ' + c.fontWeight; }; const a = f('[data-testid=filter-toggle]'), b = f('[data-testid=columns-menu]'); return a === b ? '' : 'Filter ' + a + ', Columns ' + b; })()";

/// A list: when it has selection boxes, the first row is selected and the bulk bar says what it offers (the export always, the delete
/// only to `delete`).
async fn list(a: &Admin, coll: &str) -> Result<ListLook, String> {
    a.goto(&format!("/admin/content/{coll}")).await?;
    a.wait("[data-testid=item-row]").await?;
    a.settled().await?;
    let unlike: String = a.eval(TOOL_TYPE).await?;
    if !unlike.is_empty() {
        return Err(format!("the toolbar of {coll}: {unlike}"));
    }
    let select = a.count("[data-testid=select-row]").await + a.count("[data-testid=select-all]").await > 0;
    let mut delete = false;
    if select {
        a.click("[data-testid=item-row] [data-testid=select-row]").await?;
        a.wait("[data-testid=bulk-export]").await?;
        delete = a.count("[data-testid=bulk-delete]").await > 0;
        a.click("[data-testid=bulk-clear]").await?;
    }
    let (new, notice) = (a.count("[data-testid=new-item]").await > 0, a.count("[data-testid=list-read-only]").await > 0);
    Ok(ListLook { new, delete, notice, select })
}

/// What an item page shows about being read-only: the chip, the last crumb, whether its fields are disabled, how many required stars
/// it shows and how the panel names the collection.
const ITEM: &str = "({ chip: document.querySelector('[data-testid=save-state]')?.textContent.trim() ?? '', crumb: [...document.querySelectorAll('[data-testid=breadcrumbs] > *')].pop()?.textContent.trim() ?? '', locked: !!document.querySelector('fieldset.item-card')?.disabled, stars: document.querySelectorAll('fieldset.item-card .req').length, collection: document.querySelector('[data-testid=aside-collection]')?.textContent.trim() ?? '' })";

#[derive(serde::Deserialize)]
struct ItemLook {
    chip: String,
    crumb: String,
    locked: bool,
    stars: u32,
    collection: String,
}

/// The author's item of `authors`: read-only in every part.
async fn read_only_item(a: &Admin, t: &crate::target::Target) -> Result<(), String> {
    a.goto("/admin/content/authors/1").await?;
    a.wait("[data-testid=item-read-only]").await?;
    a.settled().await?;
    super::role_content_history::open_panel(a).await?;
    let shown = drawn(a, &WRITES).await;
    let look: ItemLook = a.eval(ITEM).await?;
    if !shown.is_empty() || !look.chip.is_empty() || look.crumb != "View author" || !look.locked || look.stars != 0 || look.collection != "Authors" {
        return Err(format!(
            "the author's item of authors draws {shown:?}, chip {:?}, crumb {:?}, fields disabled {}, {} required stars, collection {:?}",
            look.chip, look.crumb, look.locked, look.stars, look.collection
        ));
    }
    shortcut(a).await?;
    super::role_content_history::check(a, t).await
}

/// Ctrl+S on the read-only item (its values are text, so a box is only changed by hand when one is there; its lock taken off by script): the key is taken (the browser's
/// "save the page" does not open) and nothing is sent, so no message and no error appear.
pub(super) async fn shortcut(a: &Admin) -> Result<(), String> {
    let taken: bool = a
        .eval("(() => { window.__writes = 0; const f = window.fetch; window.fetch = (r, o) => { const m = ((o && o.method) || (r && r.method) || 'GET').toUpperCase(); if (m !== 'GET') window.__writes++; return f(r, o); }; const box = document.querySelector('fieldset.item-card'); box.disabled = false; const i = box.querySelector('input:not([type=checkbox]), textarea') ?? box; if (i !== box) { i.disabled = false; i.readOnly = false; i.focus(); i.value = i.value + ' changed'; i.dispatchEvent(new Event('input', { bubbles: true })); } const e = new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true, cancelable: true }); i.dispatchEvent(e); return e.defaultPrevented; })()")
        .await?;
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    let writes: u32 = a.eval("window.__writes").await?;
    let said = a.count("[data-testid^=toast]").await + a.count("[data-testid=error-alert]").await;
    if !taken || writes != 0 || said != 0 {
        return Err(format!("Ctrl+S on a read-only item: taken {taken}, {writes} writes sent, {said} messages shown"));
    }
    Ok(())
}

/// The author: authors and the site settings may only be read, articles may be added and changed but not deleted.
async fn author(a: &Admin, t: &crate::target::Target) -> Result<(), String> {
    let authors = list(a, "authors").await?;
    if authors != (ListLook { new: false, delete: false, notice: true, select: false }) {
        return Err(format!("the author's list of authors: {authors:?}"));
    }
    read_only_item(a, t).await?;
    crate::steps::items::table_look::eye_rule(a, "/admin/content/authors", "[data-testid=list-read-only]", "the author's list").await?;
    a.goto("/admin/content/site_settings").await?;
    a.wait("[data-testid=item-read-only]").await?;
    let single = drawn(a, &WRITES).await;
    let articles = list(a, "articles").await?;
    if !single.is_empty() || articles != (ListLook { new: true, delete: false, notice: false, select: true }) {
        return Err(format!("the author's site settings draw {single:?}; the list of articles: {articles:?}"));
    }
    Ok(())
}

/// The admin keeps every control and gets no notice.
async fn admin(a: &Admin) -> Result<(), String> {
    let authors = list(a, "authors").await?;
    a.goto("/admin/content/authors/1").await?;
    a.wait("[data-testid=save]").await?;
    let item = drawn(a, &["save", "delete-item", "item-read-only"]).await;
    if authors != (ListLook { new: true, delete: true, notice: false, select: true }) || item != ["save", "delete-item"] {
        return Err(format!("the admin's authors: {authors:?}; the item draws {item:?}"));
    }
    super::role_content_history::admin_compare(a).await
}

/// The pictures of the author's read-only pages, light, at 1440 and 390 px.
async fn pictures(a: &Admin) -> Result<(), String> {
    if crate::env::review_shot("probe").is_none() {
        return Ok(());
    }
    a.set_media(false, true).await?;
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        for (name, path, ready) in [
            ("list", "/admin/content/authors", "[data-testid=list-read-only]"),
            ("item", "/admin/content/authors/1", "[data-testid=item-read-only]"),
            ("panel", "/admin/content/authors/1", "[data-testid=item-read-only]"),
            ("compare", "/admin/content/authors/1", "[data-testid=item-read-only]"),
        ] {
            a.goto(path).await?;
            a.wait(ready).await?;
            if name != "list" && name != "item" {
                super::role_content_history::open_panel(a).await?;
            }
            if name == "compare" {
                super::role_content_history::closed_history(a).await?;
            }
            a.mouse_away().await?;
            a.settled().await?;
            if let Some(file) = crate::env::review_shot(&format!("author-{name}-light-{w}")) {
                a.screenshot(&file).await?;
            }
        }
    }
    Ok(())
}

/// Sign in as `role`, run `check`, and close the browser whatever happened.
async fn as_role<F, Fut>(base: &str, role: &str, check: F) -> Result<(), String>
where
    F: FnOnce(Admin) -> Fut,
    Fut: std::future::Future<Output = (Admin, Result<(), String>)>,
{
    let a = super::role_areas::sign_in(base, role).await?;
    let (a, result) = check(a).await;
    a.close().await;
    result
}

/// The author's checks and pictures, then the admin's: each only when the one before passed.
async fn people(t: &crate::target::Target, base: &str) -> Result<(), String> {
    as_role(base, "author", |a| async move {
        let r = match author(&a, t).await {
            Ok(()) => pictures(&a).await,
            e => e,
        };
        (a, r)
    })
    .await?;
    as_role(base, "admin", |a| async move {
        let r = admin(&a).await;
        (a, r)
    })
    .await
}

/// The timed part: seed the draft and versions, then check each person. The clean-up runs after it (the step above), on every path.
async fn run(t: &crate::target::Target, base: &str) -> Result<String, String> {
    super::role_content_history::seed(t).await?;
    people(t, base).await?;
    Ok("the author's authors and site settings show no create, save, delete, discard, draft, schedule or restore control, no selection, no chip and no required star, the read-only notice, and Ctrl+S sends nothing; the server refuses the author the history of an item that has a draft and versions, and the page draws none of it; the author's articles keep New without the bulk delete; the admin keeps every control and the compare's Restore".into())
}
