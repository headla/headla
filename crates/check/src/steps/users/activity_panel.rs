//! Issue #512: on a person's Activity tab a click on a row shows that entry in the right panel. Two different rows are clicked and the
//! panel names each one's own event; the picked row is marked; Escape and the close button close the panel and the keyboard returns to
//! the list; the panel tells who, when (to the second) and from where, and a field change tells before and after.

use crate::driver::Admin;

const ROW: &str = "[data-testid=user-activity-row]";
const TITLE: &str = "[data-testid=aside-title]";

/// The title the table gives row number `n` (the phone layout's line, which every layout draws) and the minute it shows.
fn row_facts(n: usize) -> String {
    format!(
        "(() => {{ const r = document.querySelectorAll({ROW:?})[{n}]; if (!r) return ''; \
         return [r.querySelector('.phone-line')?.textContent.trim(), (r.querySelector('.phone-stack .num')?.textContent.match(/\\d\\d:\\d\\d/) || [''])[0]].join('|'); }})()"
    )
}

/// The panel's title and the value of the row `label` of its list ('' when it has none).
fn panel_value(label: &str) -> String {
    format!(
        "(() => {{ const dt = [...document.querySelectorAll('[data-testid=aside-selection] dt')].find(d => d.innerText === {label:?}); \
         return dt ? dt.nextElementSibling.innerText.trim() : ''; }})()"
    )
}

/// Click row `n` and wait for the panel to show a row.
async fn click_row(a: &Admin, n: usize) -> Result<(), String> {
    let id: String = a
        .eval(&format!("document.querySelectorAll({ROW:?})[{n}].dataset.id"))
        .await?;
    a.click(&format!("{ROW}[data-id=\"{id}\"]")).await?;
    a.wait("[data-testid=aside-selection]").await?;
    a.settled().await
}

/// Click row `n` and check that the panel shows that row's own event, with the row marked as the picked one.
async fn show_row(a: &Admin, n: usize) -> Result<String, String> {
    let want: String = a.eval(&row_facts(n)).await?;
    let (title, minute) = want.split_once('|').unwrap_or_default();
    if title.is_empty() || minute.is_empty() {
        return Err(format!("row {n} of the person's activity has no title or time: {want:?}"));
    }
    click_row(a, n).await?;
    let got: String = a.eval(&format!("document.querySelector({TITLE:?})?.textContent.trim() || ''")).await?;
    if got != title {
        return Err(format!("row {n} says {title:?} but the panel's title is {got:?}"));
    }
    // The exact time: the minute of the row, and seconds after it.
    let when: String = a.eval(&panel_value("When")).await?;
    let exact: bool = a
        .eval(&format!("/{minute}:\\d\\d/.test({when:?})"))
        .await?;
    if !exact {
        return Err(format!("row {n}: the panel's time {when:?} is not {minute} to the second"));
    }
    let marked: bool = a
        .eval(&format!("document.querySelectorAll({ROW:?})[{n}].classList.contains('active') && document.querySelectorAll('{ROW}.active').length === 1"))
        .await?;
    if !marked {
        return Err(format!("row {n} is not the one marked as picked"));
    }
    Ok(want)
}

/// Two rows with different facts, one after the other: each shows its own event; then the panel closes both ways.
pub(crate) async fn each_row_has_its_own_details(a: &Admin) -> Result<(), String> {
    let rows: i64 = a.eval(&format!("document.querySelectorAll({ROW:?}).length")).await?;
    let first: String = a.eval(&row_facts(0)).await?;
    let mut other = None;
    for n in 1..rows as usize {
        if a.eval::<String>(&row_facts(n)).await? != first {
            other = Some(n);
            break;
        }
    }
    let Some(other) = other else {
        return Err("every row of the person's activity says the same: two different rows are needed".into());
    };
    // The rows differ in their facts; the panel must also differ in the entry it shows (the id of the row is its own).
    let ids: Vec<String> = a.eval(&format!("[...document.querySelectorAll({ROW:?})].map(r => r.dataset.id)")).await?;
    if ids[0] == ids[other] {
        return Err("two rows of the person's activity have the same id".into());
    }
    show_row(a, 0).await?;
    show_row(a, other).await?;
    closes(a, "Escape", other).await?;
    show_row(a, 0).await?;
    closes(a, "button", 0).await?;
    // Another tab has no such row: with an entry shown, the Profile tab's panel shows the account (the entry is let go).
    show_row(a, 0).await?;
    a.click("[data-testid=tab-profile]").await?;
    a.wait_until("the account in the panel", "!document.querySelector('[data-testid=aside-selection]')").await?;
    a.click("[data-testid=tab-activity]").await?;
    a.wait_until("the changes", &format!("document.querySelectorAll({ROW:?}).length >= 1")).await?;
    if a.count("[data-testid=aside-selection]").await > 0 {
        return Err("back on the Activity tab the panel still shows the entry of before".into());
    }
    Ok(())
}

/// Close the panel the way `how` says: the Escape key with the focus on the panel's title, or its close button.
pub(super) async fn close_panel(a: &Admin, how: &str) -> Result<(), String> {
    if how == "Escape" {
        a.eval::<bool>(&format!("(() => {{ document.querySelector({TITLE:?}).focus(); return true; }})()")).await?;
        a.press("Escape").await
    } else {
        a.click("[data-testid=aside-close]").await
    }
}

/// Close the panel with `how` ("Escape" or "button"): it is gone, no row is shown any more (a reopened panel shows the account, not
/// this entry), and the keyboard is on the list again.
async fn closes(a: &Admin, how: &str, n: usize) -> Result<(), String> {
    close_panel(a, how).await?;
    a.wait_until("the panel to close", "!document.querySelector('[data-testid=aside-selection]')").await?;
    let on_list: bool = a
        .eval("!!document.activeElement?.closest('[role=grid]')")
        .await?;
    if !on_list {
        return Err(format!("after {how} closed the panel (row {n}) the keyboard is not on the list"));
    }
    // The grid points at the row the panel showed (`aria-activedescendant`), and that row is still the marked one.
    let on_row: bool = a
        .eval(&format!(
            "(() => {{ const row = document.querySelectorAll({ROW:?})[{n}]; const grid = document.activeElement; \
             return !!row && grid?.getAttribute('aria-activedescendant') === row.id && row.classList.contains('active'); }})()"
        ))
        .await?;
    if !on_row {
        return Err(format!("after {how} closed the panel the focused grid does not point at row {n}"));
    }
    // Open it again with its shortcut: the account of the person, not the entry that was shown.
    a.eval::<bool>("(() => { document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: ']', bubbles: true })); return true; })()").await?;
    a.settled().await?;
    let stale: i64 = a.count("[data-testid=aside-selection]").await as i64;
    if stale > 0 {
        return Err(format!("after {how} the reopened panel still shows the entry"));
    }
    Ok(())
}

/// Click rows until the panel shows a field change (it has a Changes card with a value before) or a sign-in (its title says so), and
/// stay on one that also names its client when there is one. False when no row shows the kind.
async fn pick_kind(a: &Admin, changes: bool) -> Result<bool, String> {
    let rows: i64 = a.eval(&format!("document.querySelectorAll({ROW:?}).length")).await?;
    let mut fallback = None;
    for n in 0..rows as usize {
        click_row(a, n).await?;
        let title: String = a.eval(&format!("document.querySelector({TITLE:?})?.textContent || ''")).await?;
        let found = if changes {
            a.count("[data-testid=aside-changes] [data-testid^=change-before-]").await > 0
        } else {
            title.contains("signed in")
        };
        if !found {
            continue;
        }
        // A field change is pictured by an update (a value before and after), a sign-in by one that names its client.
        let best = if changes {
            title.contains("updated")
        } else {
            a.eval::<String>(&panel_value("Client")).await? != "—"
        };
        if best {
            return Ok(true);
        }
        fallback.get_or_insert(n);
    }
    // A field change is pictured by an update only: a delete shows no readable before and after.
    match fallback {
        Some(n) if !changes => click_row(a, n).await.map(|()| true),
        _ => Ok(false),
    }
}

/// The panel tells who, when and from where, and (for a field change) what it was and what it is now.
async fn facts_of(a: &Admin, changes: bool) -> Result<(), String> {
    for label in ["By", "Email", "When", "IP address", "Client"] {
        let value: String = a.eval(&panel_value(label)).await?;
        // The address and the client are a dash for work Headla did itself (the demo's own sign-in).
        if value.is_empty() || (value == "—" && !["IP address", "Client"].contains(&label)) {
            return Err(format!("the panel has no {label:?} row"));
        }
        // Each value is one line: not wrapped under its label.
        let lines: i64 = a
            .eval(&format!("(() => {{ const dt = [...document.querySelectorAll('[data-testid=aside-selection] dt')].find(d => d.innerText === {label:?}); const r = document.createRange(); r.selectNodeContents(dt.nextElementSibling); return new Set([...r.getClientRects()].map(x => Math.round(x.top))).size; }})()"))
            .await?;
        if lines > 1 {
            return Err(format!("the {label:?} value of the panel is on {lines} lines"));
        }
    }
    let by: String = a.eval(&panel_value("By")).await?;
    let title: String = a.eval(&format!("document.querySelector({TITLE:?})?.textContent || ''")).await?;
    // No raw id and no cut-off text: an item that has no name is a dash, and the title never ends in "…".
    let item: String = a.eval(&panel_value("Item")).await?;
    let raw_id: bool = a
        .eval(&format!("/[0-9a-f]{{8}}-[0-9a-f]{{4}}-/i.test({:?})", format!("{title} {item}")))
        .await?;
    if raw_id || title.contains('…') || item.contains('…') {
        return Err(format!("the panel shows a raw or cut-off id: {title:?} / {item:?}"));
    }
    let name = by.as_str();
    if !changes && !title.contains(name) {
        return Err(format!("the sign-in panel says {by:?} by, the title {title:?}"));
    }
    if changes {
        let (after, mono): (i64, i64) = (
            a.count("[data-testid=aside-changes] [data-testid^=change-after-]").await as i64,
            a.count("[data-testid=aside-changes] .change-field.mono").await as i64,
        );
        let before: i64 = a.count("[data-testid=aside-changes] [data-testid^=change-before-]").await as i64;
        if before == 0 {
            return Err("the changed fields show no value before the change".into());
        }
        if after == 0 {
            return Err("the changed fields show no value after the change".into());
        }
        if mono > 0 {
            return Err("a changed field is named in the code face".into());
        }
    }
    Ok(())
}

/// Pictures of the panel for a sign-in and for a field change, light and dark, at 1440 and 390 px (`shots/review-512/`). On a phone the
/// field change has a second picture, scrolled to its Changes card.
pub(crate) async fn pictures(a: &Admin) -> Result<(), String> {
    let dir = crate::shots::review_dir(512).await?;
    for (kind, changes) in [("sign-in", false), ("change", true)] {
        // Rows are clicked in the light wide window: at a phone's width the panel is a sheet over them.
        a.set_media(false, false).await?;
        a.resize(1440, 900).await?;
        a.wait_until("the layout", "window.innerWidth === 1440").await?;
        if !pick_kind(a, changes).await? {
            return Err(format!("the person's activity has no {kind} to picture"));
        }
        facts_of(a, changes).await?;
        for (theme, dark) in [("light", false), ("dark", true)] {
            a.set_media(dark, false).await?;
            for (w, h) in [(1440u32, 900u32), (390, 844)] {
                a.resize(w, h).await?;
                a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
                a.settled().await?;
                at_top(a, w == 390).await?;
                a.screenshot(&dir.join(format!("activity-{kind}-{theme}-{w}.png"))).await?;
                if w == 390 && changes {
                    a.eval::<bool>("(() => { document.querySelector('[data-testid=aside-changes]')?.scrollIntoView({ block: 'start' }); return true; })()").await?;
                    a.settled().await?;
                    a.screenshot(&dir.join(format!("activity-{kind}-{theme}-390-changes.png"))).await?;
                }
            }
        }
    }
    a.set_media(false, false).await?;
    a.resize(1280, 800).await
}

/// Put every scrolled part of the page back to its top, so the page header with its tabs and the panel's first rows show. On a phone the
/// panel is a sheet over the list: the picked row is then scrolled up above the sheet, with room for the page header over it.
async fn at_top(a: &Admin, phone: bool) -> Result<(), String> {
    a.eval::<bool>("(() => { for (const e of document.querySelectorAll('*')) { if (e.scrollTop) e.scrollTop = 0; } window.scrollTo(0, 0); return true; })()").await?;
    if phone {
        a.eval::<bool>(&format!(
            "(() => {{ const row = document.querySelector('{ROW}.active'); if (!row) return true; row.scrollIntoView({{ block: 'start' }}); \
             let s = row.parentElement; while (s && s.scrollHeight <= s.clientHeight) s = s.parentElement; \
             if (s) s.scrollTop = Math.max(0, s.scrollTop - 230); return true; }})()"
        ))
        .await?;
    }
    a.settled().await
}

/// Make two updates by the signed-in person (the title of an article changed and put back), so the newest rows of their Activity tab are
/// field changes with a readable value before and after, whatever the steps before left in the log. (A change of a person's own fields
/// records no values, only their roles.)
pub(crate) async fn make_updates(a: &Admin) -> Result<(), String> {
    const TITLE: &str = "document.querySelector('[data-testid=field-title]')?.value || ''";
    // Any article that is still there: the first row of the list (earlier steps removed some).
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    let id: String = a.eval("document.querySelector('[data-testid=item-row]').dataset.id").await?;
    let page = format!("/admin/content/articles/{id}");
    a.goto(&page).await?;
    a.wait_until("the item", &format!("({TITLE}).length > 0")).await?;
    let old: String = a.eval(TITLE).await?;
    // A save closes the form: the item is opened again for the second change, which puts the title back.
    for (n, next) in [format!("{old} (edited)"), old.clone()].into_iter().enumerate() {
        if n > 0 {
            a.goto(&page).await?;
            a.wait_until("the item", &format!("({TITLE}).length > 0")).await?;
        }
        a.set_value("[data-testid=field-title]", &next).await?;
        a.click("[data-testid=save]").await?;
        a.wait_toast("saved").await?;
    }
    Ok(())
}
