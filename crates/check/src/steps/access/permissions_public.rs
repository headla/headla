//! Issue #576, part of the step `permissions`: the public role's cells never offer Blocked, since everyone who signs in holds its
//! grants, and a deny stored on it before the rule is shown as it is, shown as No with the note that blocking the public role has no effect. The pictures are
//! taken when the run names a folder for them (`HEADLA_CHECK_SHOTS`): the open menu and the old deny, light, at 1440 and 390 px.
//! The old deny is removed on every path, and one a killed run left is removed before it is stored again (issue #729): a public deny
//! left behind would change what later steps see. A failed removal is reported together with a failed seed or check (issue #865).

use crate::driver::Admin;
use crate::target::{Request, Target};
use headla::libs::core::ANON_ROLE;
use serde_json::json;

/// The widths and heights of the pictures.
const SIZES: [(u32, u32); 2] = [(1440, 900), (390, 844)];

/// A public deny as an earlier build could store it (the API refuses a new one), then a change of the role so every instance
/// reads the grants again. Only with the server in the process, which owns the database.
async fn store_old_deny(t: &Target, admin: Option<&str>) -> Result<bool, String> {
    let Some(local) = t.local() else {
        return Ok(false);
    };
    sqlx::query("INSERT INTO headla_grants (role_id, collection, privilege, effect) VALUES ($1, 'articles', 'delete', 'deny')")
        .bind(ANON_ROLE)
        .execute(&local.db.pool)
        .await
        .map_err(|e| format!("could not store an old public deny: {e}"))?;
    let reload = Request::new("PATCH", &format!("/roles/{ANON_ROLE}")).token(admin).body(json!({}));
    let r = t.call(reload).await;
    if r.status != 200 {
        return Err(format!("the public role could not be read again: {} {}", r.status, r.text));
    }
    Ok(true)
}

/// Take every old public deny away through the API (removing a grant is allowed); how many there were.
async fn remove_old_denies(t: &Target, admin: Option<&str>) -> Result<usize, String> {
    let admin = admin.ok_or("the admin could not sign in to the API")?;
    let list = t.call(Request::new("GET", "/permissions").token(Some(admin))).await;
    if list.status != 200 {
        return Err(format!("the grants could not be listed: {}", list.status));
    }
    let old: Vec<String> = list
        .data()
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| g["role"] == ANON_ROLE && g["collection"] == "articles" && g["privilege"] == "delete" && g["effect"] == "deny")
        .filter_map(|g| g["id"].as_i64().map(|id| format!("/permissions/{id}")))
        .collect();
    let found = old.len();
    crate::clean::remove(t, admin, old).await.map(|()| found)
}

/// The menu of the See cell has No, All and Some and no Blocked; the old deny says it no longer applies, on one line.
async fn cells(a: &Admin, old: bool, w: u32) -> Result<(), String> {
    a.click("[data-testid=grant-articles-select]").await?;
    a.wait("[data-testid=level-articles-select-all]").await?;
    let items: Vec<String> = a
        .eval("[...document.querySelectorAll('[data-testid=level-articles-select-list] [role=menuitem]')].map(b => b.innerText.trim())")
        .await?;
    if items != ["No", "All", "Some"] {
        return Err(format!("the public role's menu at {w}px offers {items:?}, not No, All and Some"));
    }
    // The menu lines up with the cell that opened it, and only the chosen item carries a check mark.
    let fit: Vec<f64> = a
        .eval("(() => { const m = document.querySelector('[data-testid=level-articles-select-list]').getBoundingClientRect(); const c = document.querySelector('[data-testid=grant-articles-select]').getBoundingClientRect(); return [m.left - c.left, m.width - c.width, c.width, document.querySelectorAll('[data-testid=level-articles-select-list] .menu-item-check').length]; })()")
        .await?;
    // The menu opens under its cell (the page makes room for it first): its top is at the foot of the cell, and it covers neither the
    // "See" column label nor a heading above the cell (#914).
    let seen: String = a
        .eval("(() => { const m = document.querySelector('[data-testid=level-articles-select-list]').getBoundingClientRect(); const cell = document.querySelector('[data-testid=grant-articles-select]'); const c = cell.getBoundingClientRect(); \
            if (m.top < c.bottom - 1) return 'its top is ' + Math.round(c.bottom - m.top) + ' px above the foot of its cell'; \
            const hit = [...document.querySelectorAll('th, h1, h2, h3, [role=columnheader]')].filter(e => !cell.contains(e) && e.getClientRects().length && e.getBoundingClientRect().top < c.top).find(e => { const r = e.getBoundingClientRect(); return r.bottom > m.top && r.top < m.bottom && r.right > m.left && r.left < m.right; }); \
            const free = r => r.top >= 0 && r.bottom <= innerHeight && !(r.bottom > m.top && r.top < m.bottom && r.right > m.left && r.left < m.right); \
            const th = [...document.querySelectorAll('th, [role=columnheader]')].find(e => e.textContent.trim() === 'See' && e.getClientRects().length); \
            const tr = cell.closest('td'); const label = th ? th.getBoundingClientRect() : tr && tr.dataset.act === 'See' && { top: tr.getBoundingClientRect().top, bottom: tr.getBoundingClientRect().top + 22, left: tr.getBoundingClientRect().left, right: c.right }; \
            if (!label) return 'the See column label is not on the page'; if (!free(label)) return 'the See column label is out of the window or under the menu'; \
            const head = [...document.querySelectorAll('h1, h2, h3')].filter(e => e.getClientRects().length && e.getBoundingClientRect().top < c.top).pop(); \
            return head && !free(head.getBoundingClientRect()) ? 'the heading ' + head.textContent.trim().slice(0, 30) + ' is out of the window or under the menu' : hit ? 'it covers ' + hit.textContent.trim().slice(0, 30) : ''; })()")
        .await?;
    if !seen.is_empty() {
        return Err(format!("the public role's menu at {w}px is wrong: {seen}"));
    }
    a.mouse_away().await?;
    a.settled().await?;
    if let Some(file) = crate::env::review_shot(&format!("public-role-menu-light-{w}")) {
        a.screenshot(&file).await?;
    }
    if !matches!(fit.as_slice(), [dl, dw, _, 1.0] if dl.abs() <= 1.0 && dw.abs() <= 1.0) {
        return Err(format!("the public role's menu at {w}px does not line up with its cell, or has not one check (left gap, width gap, cell width, checks: {fit:?})"));
    }
    if old {
        let note = a.text("[data-testid=level-articles-delete-note]").await?;
        let tip = a.text_attr("[data-testid=grant-articles-delete]", "title").await?;
        if !tip.contains("Blocking the public role has no effect") {
            return Err(format!("the old public deny's tooltip at {w}px is \"{tip}\""));
        }
        let shown: Vec<String> = a
            .eval("(() => { const c = document.querySelector('[data-testid=level-articles-delete]'); return [c.dataset.level, c.querySelector('.level-line').innerText.trim(), c.dataset.effect]; })()")
            .await?;
        if shown != ["no", "No", ""] {
            return Err(format!("the old public deny at {w}px is shown as {shown:?}, not as No"));
        }
        let fits: Vec<f64> = a
            .eval("(() => { const n = document.querySelector('[data-testid=level-articles-delete-note]'); const b = document.querySelector('[data-testid=grant-articles-delete]'); return n && b ? [n.scrollWidth, n.clientWidth, n.getClientRects().length, b.scrollWidth, b.clientWidth] : []; })()")
            .await?;
        let one_line = matches!(fits.as_slice(), [sw, cw, 1.0, bsw, bcw] if sw <= &(cw + 1.0) && bsw <= &(bcw + 1.0));
        if note != "Not applied" || !one_line {
            return Err(format!("the old public deny at {w}px says \"{note}\" (note and button widths, scroll then shown: {fits:?})"));
        }
    }
    a.press("Escape").await
}

/// The public role's Access table at both widths, ending at the desktop width.
async fn widths(a: &Admin, old: bool) -> Result<(), String> {
    a.set_media(false, true).await?;
    let mut checked = Ok(());
    for (w, h) in SIZES {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        a.goto(&format!("/admin/roles/{ANON_ROLE}")).await?;
        a.click("[data-testid=tab-permissions]").await?;
        a.wait("[data-testid=grant-articles-select]").await?;
        checked = cells(a, old, w).await;
        if checked.is_err() {
            break;
        }
    }
    let resized = a.resize(1440, 900).await;
    checked.and(resized)
}

/// Check the public role's Access table at both widths; returns what was proved. The old deny is taken away on every path.
pub(super) async fn public_role(a: &Admin, t: &Target) -> Result<String, String> {
    let admin = t.admin().await;
    remove_old_denies(t, admin.as_deref()).await?;
    let stored = store_old_deny(t, admin.as_deref()).await;
    let checked = match &stored {
        Ok(old) => widths(a, *old).await,
        Err(e) => Err(e.clone()),
    };
    let removed = remove_old_denies(t, admin.as_deref()).await;
    // A failed removal is reported with a failed seed or check, never lost behind it (issue #865).
    let found = removed.as_ref().ok().copied();
    let old = crate::clean::all(stored.and_then(|old| checked.map(|()| old)), [removed.map(|_| ())])?;
    if found == Some(0) && old {
        return Err("the old public deny was not listed".into());
    }
    Ok(format!(
        "the public role's cells offer No, All and Some, never Blocked, at 1440 and 390 px{}",
        if old { ", and an old public deny is shown as \"No · Not applied\" on one line" } else { "" }
    ))
}
