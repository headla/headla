//! Issue #45: edit an item, then open its entry in the activity log: the right
//! panel shows who, when, the request, the item link and the values before
//! and after.

use crate::driver::Admin;
use crate::report::Report;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("details", 130)];

const TITLE: &str = "(document.querySelector('[data-testid=field-title]')?.value || '')";

/// Rename article 5 through the form; returns (old title, new title).
async fn edit_item(a: &Admin) -> Result<(String, String), String> {
    a.goto("/admin/content/articles/5").await?;
    a.wait_until("the item", &format!("{TITLE}.length > 0"))
        .await?;
    let old: String = a.eval(TITLE).await?;
    let new = format!("{old} (edited)");
    a.set_value("[data-testid=field-title]", &new).await?;
    a.click("[data-testid=save]").await?;
    a.wait_toast("saved").await?;
    Ok((old, new))
}

/// The filters of the list (issue 409): the days box is as wide as its words (no empty space before the calendar button, no word cut off),
/// the filters keep one row whenever they fit on one, the Columns button stands on their first row, and every control of it is as high.
const FILTER_ROW: &str = "(() => { const box = document.querySelector('.filter-when .range-box'); if (!box) return 'no days box'; \
    const pen = document.createElement('canvas').getContext('2d'); \
    for (const i of box.querySelectorAll('input')) { const s = getComputedStyle(i); pen.font = s.fontWeight + ' ' + s.fontSize + ' ' + s.fontFamily; \
      const words = pen.measureText(i.value || i.placeholder).width + parseFloat(s.paddingLeft) + parseFloat(s.paddingRight); \
      if (i.clientWidth - words > 16) return 'the days box has ' + Math.round(i.clientWidth - words) + ' px of empty space after ' + (i.value || i.placeholder); \
      if (words > i.clientWidth + 1) return 'a day box cuts off ' + (i.value || i.placeholder); } \
    const bar = document.querySelector('.dt-filters.foldable'), kids = [...bar.children].filter(k => k.getBoundingClientRect().width > 0); \
    const space = parseFloat(getComputedStyle(bar).columnGap) || 0; \
    const need = kids.reduce((s, k) => s + k.getBoundingClientRect().width, 0) + space * (kids.length - 1); \
    const rows = new Set(kids.map(k => Math.round(k.getBoundingClientRect().top))).size; \
    if (bar.clientWidth >= need + 1 && rows > 1) return 'the filters break onto ' + rows + ' rows though they fit on one'; \
    const cols = document.querySelector('[data-testid=columns-menu]').getBoundingClientRect(); \
    if (Math.abs(cols.top - kids[0].getBoundingClientRect().top) > 1) return 'the Columns button is not on the first row of the filters'; \
    const high = [...bar.querySelectorAll('.select-box, .range-box')].map(e => Math.round(e.getBoundingClientRect().height)); \
    if (high.some(h => h !== Math.round(cols.height))) return 'the filters are ' + high.join(', ') + ' px high, the Columns button ' + Math.round(cols.height); \
    return 'ok'; })()";

/// With the details panel open on a wide window (issue 409), the filters and the Columns button still stand on one row, and no
/// filter cuts off its words to get there.
const OPEN_ROW: &str = "(() => { if (innerWidth < 1440) return 'ok'; const bar = document.querySelector('.dt-filters.foldable'); \
    const kids = [...bar.children, document.querySelector('[data-testid=columns-menu]')].filter(k => k.getBoundingClientRect().width > 0); \
    const rows = new Set(kids.map(k => Math.round(k.getBoundingClientRect().top))).size; \
    if (rows > 1) return 'with the panel open at ' + innerWidth + ' px the filters break onto ' + rows + ' rows'; \
    const cut = [...bar.querySelectorAll('.select-value, .select-placeholder')].find(e => e.scrollWidth > e.clientWidth + 1); \
    return cut ? 'with the panel open a filter cuts off ' + cut.textContent : 'ok'; })()";

/// The id of the newest update of article 5 in the list ("" until it is there). The steps that run beside this one sign in or save
/// other records meanwhile, so a row counts only when its Collection cell is "Articles" and its Item cell is the id 5.
fn updated() -> &'static str {
    "[...document.querySelectorAll('[data-testid=activity-row]')].find(r => r.querySelector('[data-code=update]') && \
     r.querySelector('[id$=\"-c-collection\"]')?.innerText.trim() === 'Articles' && \
     r.querySelector('[id$=\"-c-item\"]')?.innerText.trim() === '5')?.dataset.id || ''"
}

/// The update of article 5 is that one: click it and read the panel.
async fn read_panel(a: &Admin, old: &str, new: &str) -> Result<(), String> {
    crate::steps::ui::hub::go(a, "nav-activity").await?;
    a.wait("[data-testid=activity-row]").await?;
    // The days say "From … to …", not a dash between two dates (issue #341).
    let range: String = a.eval("(document.querySelector('[data-testid=filter]')?.innerText || '').replace(/\\s+/g, ' ')").await?;
    let words: Vec<&str> = range.split_whitespace().collect();
    if !words.contains(&"From") || !words.contains(&"to") || range.contains('–') {
        return Err(format!("the range of days reads {range:?}"));
    }
    let bar: String = a.eval(FILTER_ROW).await?;
    if bar != "ok" {
        return Err(bar);
    }
    // The list may not hold the update yet: wait for its own row before its id is read.
    a.wait_until("the update of article 5 in the list", &format!("{} !== ''", updated())).await?;
    let id: String = a.eval(updated()).await?;
    a.click(&format!("[data-testid=activity-row][data-id=\"{id}\"]")).await?;
    a.wait("[data-testid=aside-changes]").await?;
    a.settled().await?;
    let open_row: String = a.eval(OPEN_ROW).await?;
    if open_row != "ok" {
        return Err(open_row);
    }
    let text = |sel: &str| format!("(document.querySelector({sel:?})?.innerText || '')");
    let before: String = a
        .eval(&text("[data-testid=change-before-title] .change-value"))
        .await?;
    let after: String = a
        .eval(&text("[data-testid=change-after-title] .change-value"))
        .await?;
    if before != old || after != new {
        return Err(format!(
            "before \"{before}\" / after \"{after}\", wanted \"{old}\" / \"{new}\""
        ));
    }
    let panel: String = a.eval(&text("[data-testid=app-aside]")).await?;
    // The collection is named by its label ("Articles"), not its key, in the title and the panel (issue #225).
    // The title names the person and the action; the panel lists the email, not a request id or the collection (issue 409).
    for want in ["admin@example.com", "updated"] {
        if !panel.contains(want) {
            return Err(format!("the panel does not say \"{want}\": {panel}"));
        }
    }
    let untouched = a.count("[data-testid=change-slug]").await;
    if untouched != 0 {
        return Err(format!("{untouched} unchanged field(s) listed"));
    }
    panel_reads(a).await?;
    system_fields(a).await?;
    Ok(())
}

/// The text of the panel's row with this label ("" when the panel has no such row).
async fn row_value(a: &Admin, label: &str) -> Result<String, String> {
    a.eval(&format!(
        "(() => {{ const dt = [...document.querySelectorAll('[data-testid=app-aside] dt')].find(d => d.innerText === {label:?}); return dt ? dt.nextElementSibling.innerText : ''; }})()"
    ))
    .await
}

/// The panel reads as an editor reads it: the exact time is a clock with its zone, not an ISO stamp; the email of the person is its own row;
/// no internal action code is listed; the button names what it opens.
async fn panel_reads(a: &Admin) -> Result<(), String> {
    // One time row, in the format of the list, with no ISO stamp and no second time row (issue 409).
    let when = row_value(a, "When").await?;
    let year: i64 = a.eval("new Date().getFullYear()").await?;
    let iso = (when.contains('T') && when.contains('-')) || when.contains('Z');
    if iso || !when.contains(&year.to_string()) {
        return Err(format!("the time reads \"{when}\", not a readable time"));
    }
    if !row_value(a, "Exact time").await?.is_empty() {
        return Err("the panel lists the time twice".into());
    }
    if !row_value(a, "Email").await?.contains('@') {
        return Err("the panel does not list the email of the person on its own row".into());
    }
    let button: String = a
        .eval("(document.querySelector('[data-testid=aside-open]')?.innerText || '').trim()")
        .await?;
    if button == "Open" || !button.starts_with("Open ") {
        return Err(format!("the open button reads \"{button}\", not what it opens"));
    }
    Ok(())
}

/// Bookkeeping fields sit last, folded under "System fields", and times read
/// as a person would say them.
async fn system_fields(a: &Admin) -> Result<(), String> {
    let folded: String = a
        .eval(
            "(() => { const d = document.querySelector('[data-testid=system-fields]'); if (!d) return 'missing'; \
             const inside = !!d.querySelector('[data-testid=change-date_updated]'); \
             const last = d.previousElementSibling === document.querySelector('[data-testid=change-title]'); \
             return [!d.open, inside, last, d.querySelector('summary').innerText.includes('Filled in automatically')].join('|'); })()",
        )
        .await?;
    if folded != "true|true|true|true" {
        return Err(format!(
            "system fields (folded, date_updated inside, after the title, labelled) = {folded}"
        ));
    }
    a.click("[data-testid=system-fields] summary").await?;
    // The panel grows as the fields unfold; the next click waits until it has stopped.
    a.settled().await?;
    let after: String = a
        .eval("document.querySelector('[data-testid=change-after-date_updated] .change-value').textContent")
        .await?;
    let year: i64 = a.eval("new Date().getFullYear()").await?;
    let raw = after.contains("T0")
        || after.contains("T1")
        || after.contains("T2")
        || after.contains("+00:00");
    if raw || !after.contains(&year.to_string()) {
        return Err(format!(
            "date_updated shows \"{after}\", not a readable time"
        ));
    }
    let when: String = a
        .eval("(() => { const dt = [...document.querySelectorAll('[data-testid=app-aside] dt')].find(d => d.innerText === 'When'); return dt ? dt.nextElementSibling.innerText : ''; })()")
        .await?;
    if when.contains('T') && when.contains('-') {
        return Err(format!("the panel's When reads \"{when}\""));
    }
    Ok(())
}

/// How many entries the list shows.
const ROWS: &str = "document.querySelectorAll('[data-testid=activity-row]').length";

/// Go to the list while the server refuses more than three entries at once, as it does for entries with long texts (issue #1723): the list
/// shows as many as it did before (`rows`), with its toolbar.
async fn opens_with_long_entries(a: &Admin, rows: usize) -> Result<(), String> {
    a.refuse_long_lists("/activity?", 3).await?;
    crate::steps::ui::hub::go(a, "nav-activity").await?;
    a.wait("[data-testid=activity-row]").await?;
    let shown: usize = a.eval(ROWS).await?;
    a.answer_long_lists().await?;
    if rows <= 3 || shown < rows {
        return Err(format!(
            "the list showed {rows} entries, and {shown} when they are too much for one answer"
        ));
    }
    a.wait("[data-testid=filter-action]").await
}

/// Open item from the panel; the filters narrow the list.
async fn follow_and_filter(a: &Admin) -> Result<(), String> {
    let rows: usize = a.eval(ROWS).await?;
    a.click("[data-testid=aside-open]").await?;
    if let Err(e) = a
        .wait_until(
            "the item page",
            "location.pathname === '/admin/content/articles/5'",
        )
        .await
    {
        let seen: String = a
            .eval("(() => { const b = document.querySelector('[data-testid=aside-open]'); if (!b) return 'no button'; const r = b.getBoundingClientRect(); const t = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return [r.x, r.y, r.width, r.height, t && t.tagName, t && t.className, location.pathname].join(' '); })()")
            .await
            .unwrap_or_default();
        return Err(format!("{e}: {seen}"));
    }
    opens_with_long_entries(a, rows).await?;
    a.choose("[data-testid=filter-action]", "login").await?;
    a.wait_until(
        "only sign-ins",
        "(() => { const r = [...document.querySelectorAll('[data-testid=activity-row]')]; return r.length >= 1 && r.every(x => x.innerText.toLowerCase().includes('signed in')); })()",
    )
    .await?;
    a.choose("[data-testid=filter-action]", "").await?;
    a.choose("[data-testid=filter-collection]", "articles")
        .await?;
    a.wait_until(
        "only articles",
        "(() => { const r = [...document.querySelectorAll('[data-testid=activity-row]')]; return r.length >= 1 && r.every(x => x.innerText.toLowerCase().includes('articles')); })()",
    )
    .await?;
    a.choose("[data-testid=filter-collection]", "").await
}

pub(crate) async fn activity_details(a: &Admin, r: &mut Report) {
    let checked: Result<String, String> = async {
        let (old, new) = edit_item(a).await?;
        read_panel(a, &old, &new).await?;
        follow_and_filter(a).await?;
        crate::steps::items::table_look::eye_rule(a, "/admin/activity", "[data-testid=activity-row]", "the activity list").await?;
        Ok(new)
    }
    .await;
    match checked {
        Ok(new) => r.record("details", true, format!("renamed article 5 to \"{new}\"; its activity entry opened in the right panel with the title, the email, when, only the changed fields (title before and after, not the slug), times in the reader's format, the bookkeeping fields folded under \"System fields\", and a link back to the item; the log shows as many entries when they are too much for one answer, and filters by action and collection")),
        Err(e) => r.record("details", false, format!("{e} (at {})", a.path().await)),
    }
}
