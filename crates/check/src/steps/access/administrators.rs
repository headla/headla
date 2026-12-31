//! The administrators of a project in the admin (issue #508): the Details tab of the built-in Administrator role says what the role
//! is in plain words and has no superuser switch and no delete, its Cancel and Save are in the header of the page, the New role
//! dialog has no superuser switch, and suspending the last active administrator is refused with an alert whose title names the
//! refused action, a button that brings the marked Status field into view, and a short hint under that field. Pictures of the
//! screens at 1440 px and 390 px go to `shots/review-508/` at the root of the repository.

use crate::driver::{noted, Admin};
use crate::steps::ui::faults::audit;
use headla::libs::core::demo::ADMINISTRATOR_ROLE_ID;
use serde::Deserialize;

crate::steps::auto_step!("administrators", 274, |c, r| {
    // A browser of its own: the step resizes the window, and the others that share the main browser must find it as they left it.
    if c.admin.is_none() {
        return;
    }
    let a = match Admin::open_sized(c.base, 1440, 900, false).await {
        Ok(a) => a,
        Err(e) => return r.record("administrators", false, format!("no browser: {e}")),
    };
    let result = run(&a).await;
    let at = a.path().await;
    a.close().await;
    match result {
        Ok(d) => r.record("administrators", true, d),
        Err(e) => r.record("administrators", false, format!("{e} (at {at})")),
    }
});

async fn run(a: &Admin) -> Result<String, String> {
    a.goto("/admin/").await?;
    a.sign_in("admin@example.com", crate::password::demo()).await?;
    a.wait("[data-testid=app-navbar]").await?;
    let dir = crate::shots::review_dir(508).await?;
    let role = role_details(a, &dir).await?;
    let dialog = new_role_dialog(a).await?;
    let last = last_administrator(a, &dir).await?;
    Ok(format!("{role}; {dialog}; {last}; pictures at 1440 px and 390 px"))
}

/// What the Details tab of the Administrator role shows.
const DETAILS: &str = "(() => { const q = s => document.querySelector(s); \
    return { note: (q('[data-testid=role-administrator-note]')?.innerText || '').trim(), \
      switch: !!q('[data-testid=role-superuser]') || !!q('[data-testid=role-details] [role=switch]'), \
      delete: !!q('[data-testid=role-delete]'), name: !!q('[data-testid=role-name-input]') }; })()";

#[derive(Deserialize)]
struct Details {
    note: String,
    switch: bool,
    delete: bool,
    name: bool,
}

/// The Details tab of the Administrator role: the sentence that says what it is, no switch, no delete (also not in the header menu).
async fn role_details(a: &Admin, dir: &std::path::Path) -> Result<String, String> {
    a.goto(&format!("/admin/roles/{ADMINISTRATOR_ROLE_ID}")).await?;
    a.wait("[data-testid=role-page]").await?;
    a.click("[data-testid=tab-details]").await?;
    a.wait("[data-testid=role-details]").await?;
    let d: Details = a.eval(DETAILS).await?;
    if d.switch || d.delete || !d.name {
        return Err(format!("the Details tab shows a switch ({}) or a delete ({}), or no name field", d.switch, d.delete));
    }
    // Plain words for editors (issue #508, review round 1): what the role can do, no names of the rules underneath.
    let jargon = ["grant", "polic", "superuser", "row "].iter().any(|w| d.note.to_lowercase().contains(w));
    if !d.note.contains("can do everything") || !d.note.contains("can't be deleted") || jargon {
        return Err(format!("the Details tab says \"{}\"", d.note));
    }
    let menu = a.open_menu("[data-testid=page-menu]", "[data-testid=role-rename]").await?;
    if a.count("[data-testid=role-delete-header]").await > 0 {
        return Err("the header menu offers to delete the Administrator role".into());
    }
    a.press("Escape").await?;
    // Cancel and Save are in the header, as on the page of a person (review round 2); Cancel puts back what was typed.
    if a.count("main .page-head [data-testid=role-details-save]").await != 1 || a.count("[data-testid=role-details] button.btn-filled").await > 0 {
        return Err("Save of the Details tab is not in the header of the page".into());
    }
    a.type_into("[data-testid=role-name-input]", " changed").await?;
    a.click("[data-testid=role-details-cancel]").await?;
    let name: String = a.eval(NAME_VALUE).await?;
    if name != "Administrator" {
        return Err(format!("after Cancel the name reads \"{name}\""));
    }
    shoot(a, dir, "administrator-role-details", ROLE_LOOK).await?;
    Ok(format!("the Administrator role's Details tab says it is the built-in role that can't be deleted, with no superuser switch and no delete (none in the header menu either), and Cancel and Save in the header{}", noted(&[menu])))
}

/// The value of the name box of the Details tab.
const NAME_VALUE: &str = "(() => { const f = document.querySelector('[data-testid=role-name-input]'); \
    return (f?.matches('input') ? f : f?.querySelector('input'))?.value || ''; })()";

/// The New role dialog has a name and a description, and no switch.
async fn new_role_dialog(a: &Admin) -> Result<String, String> {
    a.goto("/admin/roles").await?;
    a.click("[data-testid=new-role]").await?;
    a.wait("[data-testid=role-modal]").await?;
    let switches = a.count("[data-testid=role-modal] [role=switch], [data-testid=role-modal] input[type=checkbox]").await;
    a.press("Escape").await?;
    if switches > 0 {
        return Err(format!("the New role dialog has {switches} switch(es)"));
    }
    Ok("the New role dialog has no superuser switch".into())
}

/// The alert of the user page, once it shows.
const ALERT: &str = "(document.querySelector('[data-testid=error-alert]')?.innerText || '').trim()";

/// Suspending the only administrator (yourself) is refused, the page says why, and the account stays active.
async fn last_administrator(a: &Admin, dir: &std::path::Path) -> Result<String, String> {
    crate::steps::ui::hub::go(a, "nav-users").await?;
    a.wait_until("the users", "document.querySelectorAll('[data-testid=user-row]').length >= 3").await?;
    let id: String = a.eval("(() => { const row = [...document.querySelectorAll('[data-testid=user-row]')].find(r => r.innerText.includes('admin@example.com')); return row?.dataset.id || ''; })()").await?;
    if id.is_empty() {
        return Err("no row for admin@example.com".into());
    }
    a.goto(&format!("/admin/users/{id}")).await?;
    a.wait("[data-testid=user-status]").await?;
    a.choose("[data-testid=user-status]", "suspended").await?;
    a.watch_said().await?;
    a.click("[data-testid=user-save]").await?;
    a.wait_until("the refusal", &format!("{ALERT}.includes('only active administrator')")).await?;
    let said: String = a.eval(ALERT).await?;
    // The title names the refused action, the text the field to set back, and that field is marked (review round 1).
    if !said.starts_with("Can't suspend the last administrator") || !said.contains("Set Status back to Active") {
        return Err(format!("the page says \"{said}\""));
    }
    let marked: bool = a.eval(MARKED).await?;
    if !marked {
        return Err("the Status field is not marked as the one to change back".into());
    }
    // The error of the Status select reaches the assertive live region, once (issue #755).
    let hint: String = a.eval("document.querySelector('[data-testid=user-status-error]').innerText.trim()").await?;
    a.expect_said(&[hint.as_str()]).await?;
    // The same refusal again is said again: the announcement follows the server reply, not a change of text.
    a.click("[data-testid=user-save]").await?;
    a.expect_said(&[hint.as_str(), hint.as_str()]).await?;
    // The refusal is said once: the alert box beside the live-region line has no alert role of its own (issue #755).
    if a.count("[data-testid=error-alert][role=alert], [data-testid=error-alert] [role=alert]").await != 0 {
        return Err("the alert of the users form has an alert role of its own, so the refusal is said twice".into());
    }
    let faults: Vec<String> = a.eval(&audit::script()).await?;
    if !faults.is_empty() {
        return Err(format!("layout faults: {}", faults.join(" | ")));
    }
    shoot(a, dir, "last-administrator", USER_LOOK).await?;
    field_in_view(a, dir).await?;
    // The account is still active: the page, opened again, says so.
    a.goto(&format!("/admin/users/{id}")).await?;
    a.wait("[data-testid=user-status]").await?;
    let status: String = a.eval("document.querySelector('[data-testid=user-status]')?.innerText.trim() || ''").await?;
    if !status.contains("Active") {
        return Err(format!("after the refusal the status reads \"{status}\""));
    }
    Ok(format!("suspending the last administrator was refused with \"{said}\" and the account stayed active"))
}

/// The Status field of the person is marked, with a short hint under it that points back at the alert (one message, not two).
const MARKED: &str = "(() => { const box = document.querySelector('[data-testid=user-status]')?.closest('.select-box'); \
    const said = document.querySelector('[data-testid=user-status-error]'); \
    return !!box && box.classList.contains('invalid') && !!said && said.innerText.includes('Active') \
      && said.innerText.length <= 30 && !!document.querySelector('[data-testid=error-alert] [data-testid=refusal-go]'); })()";

/// On a phone the Status field is out of view under the alert: the button of the alert brings it into view with the focus on it.
const IN_VIEW: &str = "(() => { const f = document.querySelector('[data-testid=user-status]'), h = document.querySelector('[data-testid=user-status-error]'); \
    const b = (h || f).getBoundingClientRect(), bar = document.querySelector('main .page-head').getBoundingClientRect(); \
    return f.contains(document.activeElement) && f.getBoundingClientRect().top >= bar.bottom && b.bottom <= innerHeight; })()";

/// The button of the alert on a phone, and the picture of the marked field it brings into view.
async fn field_in_view(a: &Admin, dir: &std::path::Path) -> Result<(), String> {
    a.resize(390, 844).await?;
    a.wait_until("the layout", "window.innerWidth === 390").await?;
    a.click("[data-testid=refusal-go]").await?;
    a.wait_until("the Status field in view", IN_VIEW).await?;
    a.settled().await?;
    a.screenshot(&dir.join("last-administrator-field-390x844.png")).await?;
    a.resize(1440, 900).await
}

/// The faults of the header at any width (review rounds 1 and 2): the icon tile shows, the description sits right under the title, the
/// bar at the top has the same gutter on both sides and its buttons are apart; on a phone the title block starts level with the top of the tile; the icon buttons sit within its lines when they are alone, and beside text buttons all are one row right under it that reaches the right edge (review of issue #1257).
const HEAD: &str = "const r = s => document.querySelector(s)?.getBoundingClientRect(), out = [], mid = x => x.top + x.height / 2; \
    const tile = r('main [data-testid=page-tile]'), t = r('main [data-testid=page-title]'), s = r('main .page-head .subtitle'); \
    if (!tile || tile.width < 1) out.push('the header has no icon tile'); \
    if (t && s && s.top - t.bottom > 8) out.push('the description is ' + Math.round(s.top - t.bottom) + ' px under the title'); \
    const bar = r('[data-testid=app-header]'), brand = r('[data-testid=app-header] .brand'); \
    const ctl = [...document.querySelectorAll('[data-testid=app-header] .btn, [data-testid=app-header] .header-account')] \
      .map(e => e.getBoundingClientRect()).filter(x => x.width > 0).sort((a, b) => a.left - b.left); \
    const lg = ctl[0].left - bar.left, rg = bar.right - ctl[ctl.length - 1].right; \
    if (Math.abs(lg - rg) > 1) out.push('the bar at the top has gutters of ' + Math.round(lg) + ' and ' + Math.round(rg) + ' px'); \
    const right = ctl.filter(x => x.left > brand.right); \
    right.slice(1).forEach((x, i) => { if (x.left - right[i].right < 7.5) out.push('two buttons of the bar at the top are ' + Math.round(x.left - right[i].right) + ' px apart'); }); \
    const head = document.querySelector('main .page-head'), g = r('main .page-head > .grow'); \
    if (innerWidth <= 600 && tile && g) { \
      const icons = [...head.querySelectorAll('.page-actions > .icon-btn')].map(e => e.getBoundingClientRect()); \
      if (Math.abs(g.top - tile.top) > 2) out.push('the title block does not start level with the tile'); \
      const texts = [...head.querySelectorAll('.page-actions > .btn:not(.icon-btn)')].map(e => e.getBoundingClientRect()); \
      if (!texts.length && icons.some(i => mid(i) < g.top || mid(i) > g.bottom)) out.push('an icon button is not on the lines of the title block'); \
      if (texts.length) { \
        const row = [...texts, ...icons], below = Math.max(g.bottom, tile.bottom), top = Math.min(...row.map(x => x.top)); \
        if (row.some(x => Math.abs(mid(x) - mid(row[0])) > 1)) out.push('the buttons are not one row'); \
        const edge = head.getBoundingClientRect().right - parseFloat(getComputedStyle(head).paddingRight); \
        if (top - below > 12) out.push('the buttons are ' + Math.round(top - below) + ' px under the title'); \
        if (Math.abs(edge - Math.max(...row.map(x => x.right))) > 1) out.push('the buttons do not reach the right edge'); \
      } \
    }";

/// The Details tab: a card that starts where the tabs start, the note as wide as the fields with its text as large as their labels,
/// and a Save in the header that reads clearly (contrast of at least 4.5:1).
const ROLE_LOOK: &str = "const q = s => document.querySelector(s), n = r('[data-testid=role-administrator-note]'); \
    const i = r('[data-testid=role-name-input]'), b = r('.role-body'), tabs = r('[data-testid=role-page] [role=tablist]'); \
    if (Math.abs(n.right - i.right) > 1 || Math.abs(n.left - i.left) > 1) out.push('the note is not as wide as the fields'); \
    const size = e => parseFloat(getComputedStyle(q(e)).fontSize); \
    if (size('[data-testid=role-administrator-note] .alert-message') < size('[data-testid=role-details] label.label')) out.push('the note is smaller than the labels'); \
    if (getComputedStyle(q('.role-body')).borderTopWidth === '0px') out.push('the tab has no card'); \
    if (Math.abs(b.left - tabs.left) > 1) out.push('the card starts at ' + Math.round(b.left) + ', the tabs at ' + Math.round(tabs.left)); \
    if (b.right - i.right > 40) out.push('the fields stop ' + Math.round(b.right - i.right) + ' px short of the right edge of the card'); \
    const lum = c => { const v = c.match(/[\\d.]+/g).slice(0, 3).map(x => { x /= 255; return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }); \
      return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]; }; \
    const save = getComputedStyle(q('[data-testid=role-details-save]')), l1 = lum(save.color), l2 = lum(save.backgroundColor); \
    const ratio = (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05); \
    if (ratio < 4.5) out.push('Save has a contrast of ' + ratio.toFixed(1) + ':1');";

/// The page of the last administrator: on a phone Save is a wide target; the button of the alert is a standard button (the height
/// and text size of Save, with an icon) an even gap under the sentence.
const USER_LOOK: &str = "const save = r('[data-testid=user-save]'), go = r('[data-testid=refusal-go]'); \
    if (innerWidth <= 600 && save.width < 100) out.push('Save is ' + Math.round(save.width) + ' px wide'); \
    const fs = s => getComputedStyle(document.querySelector(s)).fontSize; \
    if (Math.abs(go.height - save.height) > 1) out.push('the button of the alert is ' + Math.round(go.height) + ' px high, Save ' + Math.round(save.height)); \
    if (fs('[data-testid=refusal-go]') !== fs('[data-testid=user-save]')) out.push('the button of the alert has smaller text than Save'); \
    if (!document.querySelector('[data-testid=refusal-go] svg')) out.push('the button of the alert has no icon'); \
    const said = [...document.querySelector('[data-testid=error-alert] .alert-message').childNodes].find(n => n.nodeType === 3 && n.textContent.trim()); \
    const range = document.createRange(); if (said) range.selectNodeContents(said); \
    if (!said || go.top - range.getBoundingClientRect().bottom < 8) out.push('the button of the alert sits tight under the sentence');";

/// The picture of the page at 1440 px and at 390 px, with the layout settled; `look` adds the faults of this page to the header's.
async fn shoot(a: &Admin, dir: &std::path::Path, name: &str, look: &str) -> Result<(), String> {
    for (w, h) in [(1440u32, 900u32), (390, 844)] {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        a.settled().await?;
        let faults: Vec<String> = a.eval(&format!("(() => {{ {HEAD} {look} return out; }})()")).await?;
        if !faults.is_empty() {
            return Err(format!("{name} at {w} px: {}", faults.join("; ")));
        }
        a.screenshot(&dir.join(format!("{name}-{w}x{h}.png"))).await?;
    }
    a.resize(1440, 900).await
}
