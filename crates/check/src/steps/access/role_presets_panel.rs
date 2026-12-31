//! The "Fill in" block of the access panel (issue #1311): on the Edit cell of the articles the third question has a block "Fill in" that
//! lists the fields a preset can fill (no key, no field Headla fills in), takes a value in the field's own control or "the signed-in
//! person", marks a row "When left empty" or "Always this value" by whether the role may write the field, and is saved as the presets of
//! the grant. The step adds a preset for the status and one for the title, saves, reads the grant through the API and reopens the panel.
//! Pictures: `shots/review-1311/` at 1440 px and 390 px; the block is also measured at 360 px for cut-off text.
//!
//! The closest step is `roles-page` (`roles_page.rs`), which builds a rule in the same panel; it cannot be extended, because it already
//! runs for minutes and its role is the one its sentences are read from.

use super::roles_keys::{choose, level_is, stored};
use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::json;

crate::steps::auto_step!("role-presets-panel", 272, |c, r| {
    if let Some(admin) = c.admin {
        role_presets_panel(admin, c.target, r).await;
    }
});

/// The words of the options the open list offers.
const OPTION_LABELS: &str = "Array.from(document.querySelectorAll('.popover [role=option]')).map(o => o.innerText.trim())";

/// What the block must not do at a width: cut a word off, run over its panel, or draw the two controls of a row at different heights.
const BLOCK_FACTS: &str = "(() => { const b = document.querySelector('[data-testid=panel-fill]'); const panel = document.querySelector('[data-testid=access-panel] .modal-body, [data-testid=access-panel]');
  const cut = [...b.querySelectorAll('.fill-mode, .panel-q-title, .panel-fill-help, .rule-hint')].filter(e => e.scrollWidth > e.clientWidth + 1).map(e => e.className);
  const sel = b.querySelector('.fill-foot .select-box'); const rm = b.querySelector('.fill-foot .rule-remove');
  return { cut, over: b.scrollWidth > b.clientWidth + 1, same: !sel || Math.abs(sel.getBoundingClientRect().height - rm.getBoundingClientRect().height) <= 1,
    right: b.getBoundingClientRect().right <= window.innerWidth + 1 }; })()";

pub(super) async fn open_edit(a: &Admin) -> Result<(), String> {
    choose(a, "articles-update", 2).await?;
    a.wait("[data-testid=access-panel]").await
}

/// The block is only on an add and an edit, and lists what a preset can fill.
async fn the_block(a: &Admin) -> Result<String, String> {
    open_edit(a).await?;
    a.wait("[data-testid=panel-fill]").await?;
    a.eval::<bool>("(document.querySelector('[data-testid=panel-fill-add]').scrollIntoView({ block: 'center' }), true)").await?;
    a.click("[data-testid=panel-fill-add]").await?;
    a.wait(".popover [role=option]").await?;
    let offered: Vec<String> = a.eval(OPTION_LABELS).await?;
    if !offered.iter().any(|o| o == "Status") || !offered.iter().any(|o| o == "Title") {
        return Err(format!("the block offers {offered:?}"));
    }
    if let Some(bad) = offered.iter().find(|o| ["ID", "Date created", "Date updated", "Created by", "Updated by"].contains(&o.as_str())) {
        return Err(format!("the block offers {bad:?}, which the server fills in: {offered:?}"));
    }
    a.press("Escape").await?;
    a.click("[data-testid=panel-cancel]").await?;
    choose(a, "articles-select", 2).await?;
    a.wait("[data-testid=access-panel]").await?;
    let on_read = a.count("[data-testid=panel-fill]").await;
    a.click("[data-testid=panel-cancel]").await?;
    if on_read != 0 {
        return Err("a See panel has the block Fill in".into());
    }
    Ok(format!("the block is on the Edit panel and not on See; it offers {} fields and none that Headla fills in", offered.len()))
}

/// Rows for the status (a value from its own control) and the title (the signed-in person), and how each is marked.
async fn rows(a: &Admin) -> Result<String, String> {
    open_edit(a).await?;
    a.choose("[data-testid=panel-fill-add]", "status").await?;
    a.wait("[data-testid=panel-fill-row-status]").await?;
    // A row without a value holds Done and says what is missing.
    a.wait_until("the hint", "document.querySelector('[data-testid=panel-fill-hint]')?.innerText.includes('status')").await?;
    if a.eval::<String>("document.querySelector('[data-testid=panel-save]').getAttribute('aria-disabled')").await? != "true" {
        return Err("Done does not wait for the value of the status".into());
    }
    a.choose("[data-testid=field-status]", "published").await?;
    a.choose("[data-testid=panel-fill-add]", "title").await?;
    a.wait("[data-testid=panel-fill-source-title]").await?;
    a.choose("[data-testid=panel-fill-source-title]", "person").await?;
    a.wait_until("the choice", "document.querySelector('[data-testid=panel-fill-source-title]').innerText.includes('signed-in')").await?;
    let fixed: String = a.text("[data-testid=panel-fill-source-title]").await?;
    let when: String = a.text("[data-testid=panel-fill-mode-status]").await?;
    // Only chosen fields: the status is not among them, so its row is always filled; the title is.
    a.click("[data-testid=panel-fields-some]").await?;
    a.click("[data-testid=panel-field-status]").await?;
    a.wait_until("the mark", "document.querySelector('[data-testid=panel-fill-mode-status]')?.innerText === 'Always this value'").await?;
    let kept: String = a.text("[data-testid=panel-fill-mode-title]").await?;
    a.click("[data-testid=panel-fields-all]").await?;
    a.wait_until("the mark", "document.querySelector('[data-testid=panel-fill-mode-status]')?.innerText === 'When left empty'").await?;
    a.wait_until("the sentence", "document.querySelector('[data-testid=panel-summary]').innerText.includes('filling in Status, Title')").await?;
    if fixed != "The signed-in person" || when != "When left empty" || kept != "When left empty" {
        return Err(format!("the title says {fixed:?}, the status {when:?}, the title {kept:?}"));
    }
    Ok("a row for the status takes its value from the field's own control and Done waits until it has one; the title takes the signed-in person; a field the role may not write says \"Always this value\", one it may write \"When left empty\"; the sentence says \"filling in Status, Title\"".into())
}

/// The block at three widths: no cut-off words, nothing over the edge, and the controls of a row as high as its button. Pictures at two.
async fn looks(a: &Admin) -> Result<String, String> {
    let dir = crate::shots::review_dir(1311).await?;
    for (w, h) in [(1440u32, 900u32), (390, 844), (360, 800)] {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        a.eval::<bool>("(document.querySelector('[data-testid=panel-fill]').scrollIntoView({ block: 'center' }), true)").await?;
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        let f: serde_json::Value = a.eval(BLOCK_FACTS).await?;
        if f["cut"].as_array().is_some_and(|c| !c.is_empty()) || f["over"] != false || f["same"] != true || f["right"] != true {
            a.resize(1280, 800).await?;
            return Err(format!("at {w} px the block is {f}"));
        }
        if w != 360 {
            a.screenshot(&dir.join(format!("fill-in-{w}x{h}.png"))).await?;
        }
    }
    a.resize(1280, 800).await?;
    Ok("at 1440, 390 and 360 px no word of the block is cut off, nothing runs over its edge and the choice and the button of a row are as high; pictures at 1440 and 390 px".into())
}

/// Done saves the presets with the grant; the cell counts them; the panel opens again with the same rows.
async fn saved(a: &Admin, t: &Target, token: &str, role: &str) -> Result<String, String> {
    a.click("[data-testid=panel-save]").await?;
    level_is(a, "articles-update", "some").await?;
    a.wait_until("the cell to count them", "document.querySelector('[data-testid=level-articles-update-note]')?.innerText === '2 filled in'").await?;
    let (grant, _) = stored(t, token, role).await;
    if grant["presets"] != json!({"status": "published", "title": {"_fn": "auth.uid"}}) {
        return Err(format!("the grant holds {grant}"));
    }
    open_edit(a).await?;
    a.wait("[data-testid=panel-fill-row-status]").await?;
    let value: String = a.text("[data-testid=field-status]").await?;
    let title: String = a.text("[data-testid=panel-fill-source-title]").await?;
    if !value.contains("Published") || title != "The signed-in person" {
        return Err(format!("the reopened panel says status {value:?} and title {title:?}"));
    }
    // Taking both rows out clears the presets.
    for field in ["status", "title"] {
        // A script click: the button may stand under the foot of the panel.
        a.eval::<bool>(&format!("(document.querySelector('[data-testid=panel-fill-remove-{field}]').click(), true)")).await?;
        a.wait_until("the row to go", &format!("!document.querySelector('[data-testid=panel-fill-row-{field}]')")).await?;
    }
    a.click("[data-testid=panel-save]").await?;
    let mut last = json!(null);
    for _ in 0..30 {
        let (grant, _) = stored(t, token, role).await;
        if grant["presets"].is_null() {
            return Ok("Done saved the grant with presets status = published and title = the signed-in person; the cell says \"2 filled in\"; the panel reopened with both rows; taking them out cleared the presets".into());
        }
        last = grant;
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err(format!("taking the rows out left presets on the grant: {last}"))
}

/// A cell with chosen fields and a preset counts both in the table; choosing All then clears the presets, which the server would keep.
async fn all_clears(a: &Admin, t: &Target, token: &str, role: &str) -> Result<String, String> {
    a.wait_until("the panel to close", "!document.querySelector('[data-testid=access-panel]')").await?;
    // The table reads the grants again after the save: a panel opened before that still has the rows that were taken out.
    level_is(a, "articles-update", "all").await?;
    open_edit(a).await?;
    a.choose("[data-testid=panel-fill-add]", "status").await?;
    a.choose("[data-testid=field-status]", "published").await?;
    a.click("[data-testid=panel-fields-some]").await?;
    a.click("[data-testid=panel-save]").await?;
    let both = "document.querySelector('[data-testid=level-articles-update-note]')?.innerText === 'some fields' && document.querySelector('[data-testid=level-articles-update-more]')?.innerText === '1 filled in'";
    a.wait_until("the cell to count the fields and the preset", both).await?;
    // The note fits its cell at both widths, and the table is photographed with it.
    let dir = crate::shots::review_dir(1311).await?;
    for (w, h) in [(1440u32, 900u32), (390, 844)] {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        a.eval::<bool>("(document.querySelector('[data-testid=level-articles-update-note]').scrollIntoView({ block: 'center' }), true)").await?;
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        let facts: serde_json::Value = a.eval("(() => { const n = document.querySelector('[data-testid=level-articles-update-note]'); const m = document.querySelector('[data-testid=level-articles-update-more]'); const b = n.closest('.level-btn'); const edge = b.getBoundingClientRect(); const out = [n, m].some(e => e.scrollWidth > e.clientWidth + 1 || e.getBoundingClientRect().right > edge.right || e.getBoundingClientRect().bottom > edge.bottom); return { cut: out, cell: b.clientWidth }; })()").await?;
        if facts["cut"] != false {
            a.screenshot(&dir.join(format!("fill-in-table-{w}x{h}.png"))).await?;
            a.resize(1280, 800).await?;
            return Err(format!("at {w} px the note of the cell is cut off: {facts}"));
        }
        a.screenshot(&dir.join(format!("fill-in-table-{w}x{h}.png"))).await?;
    }
    a.resize(1280, 800).await?;
    choose(a, "articles-update", 1).await?;
    level_is(a, "articles-update", "all").await?;
    let mut last = json!(null);
    for _ in 0..30 {
        let (grant, _) = stored(t, token, role).await;
        if grant["presets"].is_null() && grant["columns"].is_null() {
            open_edit(a).await?;
            a.click("[data-testid=panel-cancel]").await?;
            return Ok("a cell with chosen fields and a preset says \"some fields\" with \"1 filled in\" under it; choosing All cleared the presets and the fields".into());
        }
        last = grant;
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err(format!("All left presets or fields on the grant: {last}"))
}

/// Makes the role, runs the parts in the browser, and removes the role again whatever they said.
async fn prove(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let body = json!({"name": "Preset panel 1311"});
    let made = t.call(Request::new("POST", "/roles").token(Some(&token)).body(body)).await;
    let role = made.data()["id"].as_str().unwrap_or("").to_string();
    if role.is_empty() {
        return Err(format!("could not make a role: {}", made.text));
    }
    let done = parts(a, t, (&token, &role)).await;
    let gone = Request::new("DELETE", &format!("/roles/{role}")).token(Some(&token));
    t.call(gone).await;
    done
}

async fn parts(a: &Admin, t: &Target, (token, role): (&str, &str)) -> Result<String, String> {
    a.goto(&format!("/admin/roles/{role}")).await?;
    a.wait("[data-testid=permissions-table]").await?;
    let one = the_block(a).await?;
    let two = rows(a).await?;
    let three = looks(a).await?;
    let four = saved(a, t, token, role).await?;
    let five = all_clears(a, t, token, role).await?;
    let six = super::role_presets_panel_more::parts(a, t, (token, role)).await?;
    Ok(format!("{one}; {two}; {three}; {four}; {five}; {six}"))
}

pub(crate) async fn role_presets_panel(a: &Admin, t: &Target, r: &mut Report) {
    let outcome = prove(a, t).await;
    let at = a.path().await;
    r.record("role-presets-panel", outcome.is_ok(), outcome.unwrap_or_else(|e| format!("{e} (at {at})")));
}
