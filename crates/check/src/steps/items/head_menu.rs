//! A right-click on a column heading, or the context-menu key or Shift+F10 on a focused one, opens the column's menu (issue #513). The step
//! uses each line, checks the menu and heading look at 1440 and 390 px, light and dark, and the focus after Escape, and takes the pictures.
//! Closest step: `header_order` (same list, drags headings, opens no menu), so this is its own step.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;
use std::path::Path;

crate::steps::auto_step!("head-menu", 398, |c, r| {
    if let Some(admin) = c.admin {
        head_menu(admin, c.target, r).await;
    }
});

const MENU: &str = "[data-testid=head-menu]";

/// Dispatch a right-click on the heading `key` at its middle; true when the page took the event over (the browser's own menu is not shown).
fn right_click(key: &str) -> String {
    format!(
        "(() => {{ const h = document.querySelector('[data-testid=th-{key}]'); const r = h.getBoundingClientRect(); \
         const e = new MouseEvent('contextmenu', {{ bubbles: true, cancelable: true, button: 2, clientX: r.x + r.width / 2, clientY: r.y + r.height / 2 }}); \
         return !h.dispatchEvent(e); }})()"
    )
}

/// A key with Shift held, on the element that has the focus.
fn key_down(key: &str, shift: bool) -> String {
    format!(
        "(() => {{ const el = document.activeElement; \
         const e = new KeyboardEvent('keydown', {{ key: {key:?}, shiftKey: {shift}, bubbles: true, cancelable: true }}); \
         return !el.dispatchEvent(e); }})()"
    )
}

/// The faults of the open menu: lines of different height, a line cut off or wrapped, a menu outside the window, a line under 44 px on a phone.
const LOOK: &str = "(() => { const m = document.querySelector('[data-testid=head-menu]'); if (!m) return 'no menu'; \
    const items = [...m.querySelectorAll('[role=menuitem]')]; const out = []; const r = m.getBoundingClientRect(); \
    if (r.left < 0 || r.top < 0 || r.right > innerWidth + 0.5 || r.bottom > innerHeight + 0.5) out.push('menu outside the window'); \
    const hs = new Set(items.map(i => Math.round(i.getBoundingClientRect().height))); if (hs.size > 1) out.push('lines of different heights ' + [...hs]); \
    const need = innerWidth <= 600 ? 44 : 32; items.forEach(i => { const b = i.getBoundingClientRect(); \
      if (b.height < need - 1) out.push(i.innerText.trim() + ' is ' + Math.round(b.height) + 'px high'); \
      if (i.scrollWidth > i.clientWidth + 1) out.push(i.innerText.trim() + ' is cut off'); \
      if (b.height > 48 + (need - 32)) out.push(i.innerText.trim() + ' wraps'); }); \
    if (items.some(i => /^[a-z]+(-[a-z]+)+$/.test(i.innerText.trim()))) out.push('a key shows instead of a label'); \
    return out.join('; '); })()";

async fn open_menu(a: &Admin, key: &str) -> Result<(), String> {
    if !a.eval::<bool>(&right_click(key)).await? {
        return Err("the right-click was not taken over: the browser's own menu would show".into());
    }
    a.wait(MENU).await
}

/// The element with the focus is the one with this test id (after Escape the focus returns to what opened the menu).
async fn focus_on(a: &Admin, want: &str) -> Result<(), String> {
    let now: String = a.eval("document.activeElement?.dataset?.testid ?? document.activeElement?.tagName ?? ''").await?;
    if now == want { Ok(()) } else { Err(format!("after Escape the focus is on {now:?}, not {want:?}")) }
}

async fn closed(a: &Admin, n: u8) -> Result<(), String> {
    a.wait_until(&format!("the menu to close (close {n})"), &format!("!document.querySelector({MENU:?})")).await
}

/// Where the menu is against the point of the click: its corner within 24 px of it, or the point inside its width.
async fn at_pointer(a: &Admin, key: &str) -> Result<String, String> {
    let js = format!(
        "(() => {{ const h = document.querySelector('[data-testid=th-{key}]').getBoundingClientRect(); const m = document.querySelector({MENU:?}).getBoundingClientRect(); \
         return [h.x + h.width / 2, h.y + h.height / 2, m.left, m.top, m.right, m.bottom].map(Math.round); }})()"
    );
    let v: Vec<i64> = a.eval(&js).await?;
    let [px, py, l, t, r, b] = v[..] else { return Err("no menu box".into()) };
    // Against the window's edge the menu slides over to stay inside: the pointer is then within its width, not at its corner.
    let near_x = l - 24 <= px && px <= r + 24;
    let near_y = (t - py).abs() <= 24 || (b - py).abs() <= 24;
    if !(near_x && near_y) {
        return Err(format!("the menu is at {l},{t}-{r},{b}, not at the pointer {px},{py}"));
    }
    Ok(format!("pointer {px},{py}, menu {l},{t}"))
}

/// The menu buttons: every titled heading has one, 24 px wide, the same gap after its words (a numeric one: from its end); a numeric heading's words end where its numbers end; no sideways scroll.
const BUTTONS: &str = "(() => { const out = []; const ths = [...document.querySelectorAll('.dt-head-row .dt-th')]; \
    const gaps = new Set(); ths.forEach(h => { const l = h.querySelector('.dt-label'); const b = h.querySelector('.dt-menu-btn'); \
      if (!l || !l.textContent.trim()) return; if (!b) { out.push(l.textContent + ' has no menu button'); return; } \
      const r = b.getBoundingClientRect(), c = h.getBoundingClientRect(); if (Math.round(r.width) !== (innerWidth <= 600 ? 44 : 24)) out.push(l.textContent + ' button is ' + r.width + 'px wide'); \
      const nu = h.classList.contains('numeric'); const after = nu ? c.right : (h.querySelector('.dt-arrow') || l).getBoundingClientRect().right; \
      gaps.add(nu ? 'end ' + Math.round(c.right - r.right) : 'after ' + Math.round(r.left - after)); if (l.scrollWidth > l.clientWidth + 1) out.push(l.textContent + ' is cut off'); \
      if (r.left < l.getBoundingClientRect().right - 1) out.push(l.textContent + ' button covers its words'); }); \
    if (['end', 'after'].some(k => [...gaps].filter(g => g.startsWith(k)).length > 1)) out.push('menu buttons at different places ' + [...gaps]); \
    const sc = document.querySelector('.dt-scroll'); if (sc && sc.scrollWidth > sc.clientWidth + 1) out.push('table scrolls sideways by ' + (sc.scrollWidth - sc.clientWidth) + 'px'); \
    const row = document.querySelector('.dt-head-row'), body = document.querySelector('.dt-body-row'); \
    [...row.children].forEach((h, n) => { if (!h.classList.contains('numeric') || !body) return; const cell = body.children[n]; if (!cell) return; \
      const w = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT); let t = null, x; while ((x = w.nextNode())) { if (x.textContent.trim()) t = x; } if (!t) return; const g = document.createRange(); g.selectNodeContents(t); const l = h.querySelector('.dt-label').getBoundingClientRect(); \
      const end = g.getBoundingClientRect().right; if (Math.abs(end - l.right) > 2) out.push(h.textContent.trim() + ' ends ' + Math.round(end - l.right) + 'px from its numbers'); }); \
    return out.join('; '); })()";

/// The menu button of a heading opens the menu under it, ending at the button; another heading's button then opens that heading's menu
/// (the menu is for the heading last asked).
async fn buttons(a: &Admin) -> Result<(), String> {
    let faults = a.read_steady(BUTTONS, crate::driver::steady::STEADY_LIMIT).await?;
    if !faults.is_empty() {
        return Err(format!("heading menu buttons: {faults}"));
    }
    for key in ["title", "views"] {
        a.click(&format!("[data-testid=head-menu-btn-{key}]")).await?;
        a.wait(MENU).await?;
        let title: String = a.eval("document.querySelector('[data-testid=head-menu-title]')?.innerText.trim() ?? ''").await?;
        let want = if key == "title" { "Title" } else { "Views" };
        let inside: bool = a
            .eval(&format!(
                "(() => {{ const b = document.querySelector('[data-testid=head-menu-btn-{key}]').getBoundingClientRect(); const m = document.querySelector({MENU:?}).getBoundingClientRect(); \
                 return m.top >= b.bottom - 2 && m.top - b.bottom <= 24 && m.right <= b.right + 2; }})()"
            ))
            .await?;
        if title != want || !inside {
            return Err(format!("the {key} button opened the menu of {title:?}, under its button: {inside}"));
        }
        lines(a).await?;
        a.press("Escape").await?;
        closed(a, 1).await?;
        focus_on(a, &format!("head-menu-btn-{key}")).await?;
    }
    Ok(())
}

async fn lines(a: &Admin) -> Result<(), String> {
    let faults = a.read_steady(LOOK, crate::driver::steady::STEADY_LIMIT).await?;
    if faults.is_empty() { Ok(()) } else { Err(format!("the heading menu: {faults}")) }
}

async fn uses(a: &Admin) -> Result<(), String> {
    open_menu(a, "views").await?;
    // Sort descending from the menu; the open menu then marks it.
    a.click("[data-testid=head-sort-desc]").await?;
    if let Err(e) = a.wait_until("Views sorted descending", "document.querySelector('[data-testid=th-views]')?.getAttribute('aria-sort') === 'descending'").await {
        let now: String = a.eval("JSON.stringify([document.querySelector('[data-testid=th-views]')?.getAttribute('aria-sort'), !!document.querySelector('[data-testid=head-menu]'), location.search])").await.unwrap_or_default();
        return Err(format!("{e}; Views aria-sort, menu open, address: {now}"));
    }
    closed(a, 2).await?;
    open_menu(a, "views").await?;
    let marked: bool = a.eval("document.querySelector('[data-testid=head-sort-desc]')?.getAttribute('aria-current') === 'true'").await?;
    if !marked {
        return Err("the menu does not mark the direction the column is sorted in".into());
    }
    a.press("Escape").await?;
    closed(a, 3).await?;
    // Pin and unpin from the menu: the line says which.
    open_menu(a, "views").await?;
    a.click("[data-testid=head-pin]").await?;
    a.wait_until("Views pinned", "document.querySelector('[data-testid=th-views]')?.classList.contains('pinned') === true").await?;
    open_menu(a, "views").await?;
    let unpin: String = a.eval("document.querySelector('[data-testid=head-pin]')?.innerText.trim() ?? ''").await?;
    if unpin != "Unpin column" {
        return Err(format!("a pinned column's menu says {unpin:?}, not Unpin column"));
    }
    a.click("[data-testid=head-pin]").await?;
    a.wait_until("Views unpinned", "document.querySelector('[data-testid=th-views]')?.classList.contains('pinned') === false").await?;
    // Hide from the menu.
    open_menu(a, "views").await?;
    a.click("[data-testid=head-hide]").await?;
    a.wait_until("Views hidden", "!document.querySelector('[data-testid=th-views]')").await?;
    // Filter by the Title column opens the filter panel on that field.
    open_menu(a, "title").await?;
    a.click("[data-testid=head-filter]").await?;
    a.wait("[data-testid=filter-panel-box]").await?;
    let field: String = a.eval("document.querySelector('[data-testid=filter-field]')?.innerText ?? ''").await?;
    if !field.contains("Title") {
        return Err(format!("Filter by this column opened the panel on {field:?}, not Title"));
    }
    a.press("Escape").await
}

async fn focus_title(a: &Admin) -> Result<(), String> {
    a.eval::<bool>("(document.querySelector('[data-testid=sort-title]').focus(), true)").await.map(|_| ())
}

/// Shift+F10 and the context-menu key on the focused heading open the same menu under it; F10 alone does not.
async fn keyboard(a: &Admin) -> Result<(), String> {
    focus_title(a).await?;
    if a.eval::<bool>(&key_down("F10", false)).await? {
        return Err("F10 alone was taken over".into());
    }
    if !a.eval::<bool>(&key_down("F10", true)).await? {
        return Err("Shift+F10 on a heading was not taken over".into());
    }
    a.wait(MENU).await?;
    let under: bool = a
        .eval(&format!(
            "(() => {{ const h = document.querySelector('[data-testid=th-title]').getBoundingClientRect(); const m = document.querySelector({MENU:?}).getBoundingClientRect(); \
             return Math.abs(m.top - h.bottom) <= 24 && Math.abs(m.left - h.left) <= 24; }})()"
        ))
        .await?;
    let focus: String = a.eval("document.activeElement?.dataset?.testid ?? ''").await?;
    if !under || !focus.starts_with("head-") {
        return Err(format!("Shift+F10: menu under the heading {under}, focus on {focus:?}"));
    }
    a.press("Escape").await?;
    closed(a, 4).await?;
    focus_on(a, "sort-title").await?;
    a.eval::<bool>(&key_down("ContextMenu", false)).await?;
    a.wait(MENU).await?;
    a.press("Escape").await?;
    closed(a, 5).await?;
    focus_on(a, "sort-title").await
}

/// A column with no title has no menu (the browser's shows); the Data model headings are whole (Fields was cut to "Fi...").
async fn untitled(a: &Admin) -> Result<(), String> {
    a.goto("/admin/model/articles").await?;
    a.wait("[data-testid=th-actions]").await?;
    if a.eval::<bool>(&right_click("actions")).await? || a.eval::<bool>("!!document.querySelector('[data-testid=head-menu]')").await? {
        return Err("a right-click on an untitled column opened a menu".into());
    }
    a.goto("/admin/model").await?;
    a.wait("[data-testid=th-fields]").await?;
    let f = a.read_steady(BUTTONS, crate::driver::steady::STEADY_LIMIT).await?;
    if f.is_empty() { Ok(()) } else { Err(format!("Data model headings: {f}")) }
}

/// The menu in the dark theme, then at phone width (light): the look is read and a picture taken of each.
async fn themes_and_phone(a: &Admin) -> Result<(), String> {
    a.eval::<bool>("(document.documentElement.setAttribute('data-theme', 'dark'), true)").await?;
    let dark = async {
        open_menu(a, "title").await?;
        shot(a, "dark-1440").await?;
        lines(a).await
    }
    .await;
    a.eval::<bool>("(document.documentElement.removeAttribute('data-theme'), true)").await?;
    dark?;
    a.press("Escape").await?;
    a.resize(390, 844).await?;
    a.wait("[data-testid=item-row]").await?;
    // A stacked list hides its headings on a phone, so the menu is reached from the Columns menu: the "..." of a column's line.
    let phone = async {
        a.click("[data-testid=columns-menu]").await?;
        a.click("[data-testid=col-menu-title]").await?;
        a.wait(MENU).await?;
        lines(a).await?;
        shot(a, "light-390").await?;
        a.press("Escape").await?;
        closed(a, 6).await?;
        a.eval::<bool>("(document.querySelector('[data-testid=columns-close]')?.click(), true)").await.map(|_| ())
    }
    .await;
    a.resize(1280, 800).await?;
    phone
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let rows = (1..=3).map(|n| (format!("Head menu {n}"), format!("head-menu-{n}")));
    t.on_articles(rows, async |_| {
        a.resize(1440, 900).await?;
        a.goto("/admin/content/articles").await?;
        a.wait("[data-testid=item-row]").await?;
        open_menu(a, "views").await?;
        let place = at_pointer(a, "views").await?;
        lines(a).await?;
        std::fs::create_dir_all("shots/review-513").map_err(|e| e.to_string())?;        shot(a, "light-1440").await?;
        let used = async {
            // The picture took the focus away: close by a click outside, open again, and Escape gives the focus back to the heading's menu button.
            a.eval::<bool>("(document.querySelector('.popover-scrim:has(+ [data-testid=head-menu])')?.click(), true)").await?;
            closed(a, 8).await?;
            open_menu(a, "views").await?;
            a.press("Escape").await?;
            closed(a, 7).await?;
            focus_on(a, "head-menu-btn-views").await?;
            buttons(a).await?;
            uses(a).await?;
            keyboard(a).await?;
            themes_and_phone(a).await?;
            untitled(a).await
        }
        .await;
        // Back to the first columns, also after a fault: the steps after this one find the headings as they were.
        a.press("Escape").await?;
        a.resize(1280, 800).await?;
        a.goto("/admin/content/articles").await?;
        a.wait("[data-testid=item-row]").await?;
        a.click("[data-testid=columns-menu]").await?;
        a.click("[data-testid=columns-reset]").await?;
        a.eval::<bool>("(document.querySelector('.popover-scrim')?.click(), true)").await?;
        used?;
        Ok(format!("right-click opened the menu at the pointer ({place}); sort, pin, hide and filter work; Shift+F10 and the menu key open it under the heading; the lines line up at 1440 and 390 px, light and dark"))
    })
    .await
}

async fn shot(a: &Admin, name: &str) -> Result<(), String> {
    a.settled().await?;
    a.screenshot(Path::new(&format!("shots/review-513/head-menu-{name}.png"))).await
}

pub(crate) async fn head_menu(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("head-menu", true, d),
        Err(e) => r.record("head-menu", false, format!("{e} (at {})", a.path().await)),
    }
}
