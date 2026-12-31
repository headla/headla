//! What the second screenshot review of issue #342 measured, so it cannot come back. The closest test is `app_header` in `header.rs`, which
//! measures the bar at the top; these checks are on the bodies of five pages (account, activity, the Columns menu, the fields of the data
//! model, the header on a phone), so they are a file of their own that the header step runs after `app_header`.

use crate::driver::Admin;

/// The account page: the new address and the password side by side; the button as far under the fields as the fields are apart.
const ACCOUNT: &str = "(() => { const f = s => document.querySelector(`[data-testid=${s}]`)?.closest('.field')?.getBoundingClientRect(); \
    const a = f('new-email'), p = f('email-password'), b = document.querySelector('[data-testid=change-email]')?.getBoundingClientRect(); if (!a || !p || !b) return 'missing'; \
    const side = Math.abs(a.top - p.top) <= 1; const gap = side ? 16 : p.top - a.bottom; \
    return [side || innerWidth <= 900, Math.abs((b.top - p.bottom) - gap) <= 3].join('|'); })()";

/// Activity: the days have the visible label "When" and every row has the button that opens it.
const ACTIVITY: &str = "(() => { const w = document.querySelector('[data-testid=filter-when]'); const rows = document.querySelectorAll('[data-testid=activity-row]').length; \
    return [!!w && w.innerText.trim().startsWith('When'), rows > 0 && document.querySelectorAll('[data-testid=activity-row] [data-testid=row-preview]').length === rows].join('|'); })()";

/// The Columns menu beside a wide table: the page is not dimmed, and every row height choice has at least 12 px on each side of its word.
const COLUMNS: &str = "(() => { const s = document.querySelector('.popover-scrim'); const segs = [...document.querySelectorAll('[data-testid=columns-popover] .seg-btn')]; \
    const room = segs.map(b => { const r = document.createRange(); r.selectNodeContents(b); const t = r.getBoundingClientRect(), o = b.getBoundingClientRect(); return Math.min(t.left - o.left, o.right - t.right); }); \
    return [!!s && getComputedStyle(s).backgroundColor === 'rgba(0, 0, 0, 0)', segs.length === 3 && room.every(x => x >= 12)].join('|'); })()";

/// The fields of a collection: Add field at the right; Delete as quiet as Edit at rest and 8 px from it; a drag handle in each row; the buttons end
/// where the Columns button ends (the rows end a scroll bar earlier when the list scrolls, as the self-test's added fields make it).
const FIELDS: &str = "(() => { const q = s => document.querySelector(s); const r = e => e.getBoundingClientRect(); \
    const bar = e => { for (let p = e.parentElement; p; p = p.parentElement) { const o = getComputedStyle(p).overflowY; if ((o === 'auto' || o === 'scroll') && p.scrollHeight > p.clientHeight) { const c = getComputedStyle(p); return p.offsetWidth - p.clientWidth - parseFloat(c.borderLeftWidth) - parseFloat(c.borderRightWidth); } } return 0; }; \
    const edit = q('[data-testid=field-edit-title]'), del = q('[data-testid=field-delete-title]'), grip = q('[data-testid=sort-handle-title]'), cols = q('[data-testid=columns-menu]'), add = q('[data-testid=new-field]'); \
    if (!edit || !del || !grip || !cols || !add) return 'missing'; const card = r(q('[data-testid=table-card]')); \
    return [r(add).left > card.left + card.width / 2, getComputedStyle(del).color === getComputedStyle(edit).color, r(del).left - r(edit).right >= 7.5, \
      r(grip).width >= 24 && r(grip).right <= r(edit).left, (d => Math.abs(d) <= 1 || `off ${d.toFixed(1)}, bar ${bar(del)}, cell ${r(del.closest('.dt-cell')).right}, card ${r(q('[data-testid=table-card]')).right}`)(r(del).right + bar(del) - r(cols).right)].join('|'); })()";

/// The header on a phone: the language button stays, the demo chip goes, the account is as high as the buttons beside it, round (an avatar,
/// not one more icon button) and named as the person's account (the review of issue #544).
const PHONE_HEADER: &str = "(() => { const q = s => document.querySelector(`[data-testid=app-header] [data-testid=${s}]`); const seen = e => !!e && e.getBoundingClientRect().width > 0; \
    const l = q('language-menu'), d = q('demo-banner'), a = q('account-link')?.querySelector('.avatar'), o = q('sign-out'); \
    const round = !!a && parseFloat(getComputedStyle(a).borderTopLeftRadius) >= a.getBoundingClientRect().height / 2 - 1; \
    return [seen(l), !seen(d), !!a && !!o && Math.abs(a.getBoundingClientRect().height - o.getBoundingClientRect().height) <= 1, round, (q('account-link')?.textContent ?? '').includes('Your account')].join('|'); })()";

/// The fill of the avatar of the header: on a phone it alone marks the account page as open (the second review of issue #342).
const AVATAR_FILL: &str = "getComputedStyle(document.querySelector('[data-testid=account-link] .avatar')).backgroundColor";

/// How the letter of the header's avatar reads on its fill (review round 2 of #29: the open account page made it a dim letter on a dark
/// circle on a phone, and an invisible circle on a tinted chip on a wide window).
const AVATAR_READS: &str = "(() => { const e = document.querySelector('[data-testid=account-link] .avatar'), s = getComputedStyle(e); \
    const lum = c => { const [r, g, b] = c.match(/[\\d.]+/g).slice(0, 3).map(v => { const x = v / 255; return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; }; \
    const [hi, lo] = [lum(s.color), lum(s.backgroundColor)].sort((m, n) => n - m); \
    return (hi + 0.05) / (lo + 0.05); })()";

/// The avatar on a phone is filled on the account page and not on another page, and its letter reads at 4.5:1 or more on both.
async fn phone_current(a: &Admin) -> Result<(), String> {
    let mut fills = vec![];
    for (path, ready) in [("/admin/users", "[data-testid=table-card]"), ("/admin/account", "[data-testid=new-email]")] {
        a.goto(path).await?;
        a.wait(ready).await?;
        fills.push(a.eval::<String>(AVATAR_FILL).await?);
        let reads: f64 = a.eval(AVATAR_READS).await?;
        if reads < 4.5 {
            return Err(format!("on {path} the avatar's letter reads at {reads:.2}:1 on its fill"));
        }
    }
    if fills[0] == fills[1] {
        return Err(format!("on a phone the avatar has the fill {} on Users and on the account page alike", fills[0]));
    }
    Ok(())
}

/// The fields on a phone: Edit and the "…" menu end where the Columns button ends, and no tooltip shows at rest.
const PHONE_FIELDS: &str = "(() => { const q = s => document.querySelector(s); const m = q('[data-testid=field-menu-title]'), c = q('[data-testid=columns-menu]'); \
    const bar = e => { for (let p = e.parentElement; p; p = p.parentElement) { const o = getComputedStyle(p).overflowY; if ((o === 'auto' || o === 'scroll') && p.scrollHeight > p.clientHeight) { const s = getComputedStyle(p); return p.offsetWidth - p.clientWidth - parseFloat(s.borderLeftWidth) - parseFloat(s.borderRightWidth); } } return 0; }; \
    const off = !!m && !!c ? m.getBoundingClientRect().right + bar(m) - c.getBoundingClientRect().right : NaN; \
    return [Math.abs(off) <= 1 || `off ${off}, bar ${m ? bar(m) : '-'}, card ${q('[data-testid=table-card]').getBoundingClientRect().right}, width ${innerWidth}`, !q('.popover [role=tooltip], [role=tooltip].tooltip')].join('|'); })()";

/// Evaluate `js` on `path` (after `ready` shows) and fail unless every part is true. The right panel is closed first, as the review saw
/// the pages (an earlier step may have left it open, and the page is then narrower).
async fn holds(a: &Admin, path: &str, ready: &str, js: &str, what: &str) -> Result<(), String> {
    a.goto(path).await?;
    a.wait(ready).await?;
    if a.count("[data-testid=toggle-aside].active").await > 0 && a.eval::<bool>("innerWidth > 900").await? {
        a.click("[data-testid=toggle-aside]").await?;
        a.wait_until("the panel to close", "!document.querySelector('[data-testid=toggle-aside].active')").await?;
        // The page widens over a short slide; it is read once it is still, as a person sees it after the panel closed (issue 409).
        a.settled().await?;
    }
    let seen: String = a.eval(js).await?;
    if seen.split('|').all(|p| p == "true") {
        Ok(())
    } else {
        Err(format!("{path}: {seen} ({what})"))
    }
}

/// The checks at 1440 px (the window of the step may be narrower), then the window is as it was.
pub(crate) async fn desktop(a: &Admin) -> Result<(), String> {
    let (w, h) = size(a).await?;
    a.resize(1440, 900).await?;
    let checked = wide(a).await;
    a.resize(w, h).await?;
    checked
}

/// The size of the window now.
async fn size(a: &Admin) -> Result<(u32, u32), String> {
    let s: Vec<u32> = a.eval("[innerWidth, innerHeight]").await?;
    Ok((s.first().copied().unwrap_or(1440), s.get(1).copied().unwrap_or(900)))
}

async fn wide(a: &Admin) -> Result<(), String> {
    holds(a, "/admin/account", "[data-testid=new-email]", ACCOUNT, "email and password side by side, the button gap").await?;
    holds(a, "/admin/activity", "[data-testid=activity-row]", ACTIVITY, "the label When, a button on every row").await?;
    a.goto("/admin/users").await?;
    a.wait("[data-testid=table-card]").await?;
    a.click("[data-testid=columns-menu]").await?;
    a.wait("[data-testid=columns-popover]").await?;
    let seen: String = a.eval(COLUMNS).await?;
    a.press("Escape").await?;
    if seen != "true|true" {
        return Err(format!("the Columns menu: {seen} (the page not dimmed, room around the row heights)"));
    }
    holds(a, "/admin/model/articles", "[data-testid=field-edit-title]", FIELDS, "Add field at the right, a quiet Delete 8 px from Edit, a drag handle before the name, one right edge").await
}

/// The checks at 390 px; the window is as it was afterwards.
pub(crate) async fn phone(a: &Admin) -> Result<(), String> {
    let (w, h) = size(a).await?;
    a.resize(390, 844).await?;
    let checked = async {
        holds(a, "/admin/users/new", "[data-testid=user-email]", PHONE_HEADER, "the language button, no demo chip, the account as high as the buttons, round and named").await?;
        holds(a, "/admin/account", "[data-testid=new-email]", ACCOUNT, "the gap above the button as between the fields").await?;
        phone_current(a).await?;
        // The default columns, as the review saw them: an earlier step may have saved others for this list.
        reset_fields(a, "[data-testid=field-menu-title]").await?;
        holds(a, "/admin/model/articles", "[data-testid=field-menu-title]", PHONE_FIELDS, "the row menu at the edge of Columns, no tooltip").await
    }
    .await;
    a.resize(w, h).await?;
    // The columns of a wide window again, for the steps after this one.
    reset_fields(a, "[data-testid=field-edit-title]").await?;
    checked
}

/// Press Reset in the Columns menu of the fields of Articles: the default columns for the width of the window.
async fn reset_fields(a: &Admin, ready: &str) -> Result<(), String> {
    a.goto("/admin/model/articles").await?;
    a.wait(ready).await?;
    a.click("[data-testid=columns-menu]").await?;
    a.click("[data-testid=columns-reset]").await?;
    a.click("[data-testid=columns-done]").await?;
    a.wait_until("the Columns menu to close", "!document.querySelector('[data-testid=columns-popover]')").await
}
