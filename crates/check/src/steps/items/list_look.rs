//! The look of the content list that a reader sees first (issue #496): the page title shows no focus ring after the page loaded (focus
//! that the page itself gave it; the keyboard cannot reach it), a related item shows its title and no `#<id>`, the sort mark stands
//! right of the words in every sortable column, and the preview button of every row is named with the title of its row.
//! The closest step is `row_open` (`row_open.rs`, the same list and the same preview button); it checks what the buttons do, and
//! its file is made to hold that, so this look check is a file of its own. With `HEADLA_CHECK_SHOTS` set it saves the list at 2560, 1440 and 390 px in the light and the dark theme.

use crate::driver::Admin;
use crate::must_measure::nothing;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::{json, Value};

crate::steps::auto_step!("list-look", 399, |c, r| {
    if let Some(admin) = c.admin {
        list_look(admin, c.target, r).await;
    }
});

const LIST: &str = "/admin/content/articles";

/// The title is focused by the page after navigation: it shows no outline, also when the script focuses it again.
const TITLE_RING: &str = "(() => { const h = document.querySelector('[data-testid=page-title]'); if (!h) return 'no title'; \
    h.focus(); const s = getComputedStyle(h); \
    return s.outlineStyle === 'none' || parseFloat(s.outlineWidth) === 0 ? '' : 'outline ' + s.outlineStyle + ' ' + s.outlineWidth; })()";

/// The cells of the list that show an id after a title (`#<number>`), and the cells of the related column `author` that are only digits. The
/// step turns `show_id` on for `author` first, so the title cell is the one that could wrongly carry the id. A list with no cell with a value,
/// or with no non-empty `author` cell, measured nothing and fails (issue #1245). A phone card has no such column, so the step does not run
/// this script at 390 px and says so in its result (issue #1360).
pub(crate) const IDS: &str = concat!("(() => { const cells = [...document.querySelectorAll(\"[data-testid=items-table] [data-testid=item-row] .dt-cell:not(.dt-select):not(.dt-preview):not(.dt-filler)\")] \
    .map(c => ({ text: c.textContent.trim(), author: c.id.endsWith('-c-author') })).filter(c => c.text); \
    if (!cells.length) return ['", nothing!("the related item check", "cell with a value"), "']; \
    if (!cells.some(c => c.author)) return ['", nothing!("the related item check", "author cell with a value"), "']; \
    return cells.filter(c => /#\\d+$/.test(c.text) || (c.author && /^\\d+$/.test(c.text))).map(c => c.text); })()");

/// The body cells whose text is cut off ("…"): the free room of the card is shared, so at 1440 px no title, slug or author is cut.
const CUT: &str = "[...document.querySelectorAll('[data-testid=items-table] [data-testid=item-row] [role=gridcell]')].filter(c => \
    [c, ...c.querySelectorAll('*')].some(e => e.scrollWidth > e.clientWidth + 1)).map(c => c.textContent.trim())";

/// The sortable headings whose mark sticks out of the heading or sits left of the words, and (one more line) the columns whose gap between
/// the words and the mark differs from the first column's by more than 1 px: the mark is in the same place relative to the text in every column.
const MARKS: &str = "(() => { const out = [], gaps = []; \
    for (const b of document.querySelectorAll('[data-testid=items-table] [role=columnheader] .dt-sort')) { \
        const l = b.querySelector('.dt-label').getBoundingClientRect(), a = b.querySelector('.dt-arrow').getBoundingClientRect(), \
            h = b.closest('[role=columnheader]').getBoundingClientRect(), gap = Math.round(a.left - l.right); \
        gaps.push(b.dataset.testid + ' ' + gap); \
        if (!(a.width > 0 && a.left >= l.right - 1 && a.left >= h.left - 1 && a.right <= h.right + 1)) \
            out.push(b.dataset.testid + ': words ' + Math.round(l.left) + '-' + Math.round(l.right) + ', mark ' + Math.round(a.left) + '-' + Math.round(a.right) + ', heading ' + Math.round(h.left) + '-' + Math.round(h.right)); \
    } \
    const n = gaps.map(g => parseInt(g.split(' ').pop())); \
    if (n.length && Math.max(...n) - Math.min(...n) > 1) out.push('gap words to mark differs: ' + gaps.join(', ')); \
    return out; })()";

/// The preview buttons without a name that is `Preview` and the text of a cell of their row (the title): `name | cells`.
const BUTTONS: &str = "[...document.querySelectorAll('[data-testid=item-row]')].map(r => { \
    const b = r.querySelector('[data-testid=row-preview]'); const n = b ? b.getAttribute('aria-label') : ''; \
    const t = [...r.querySelectorAll('[role=gridcell]')].map(c => c.textContent.trim()); \
    return b && t.includes(n.replace(/^Preview /, '')) && n.startsWith('Preview ') && !b.hasAttribute('title') ? '' : n + ' | ' + t.join(', '); }).filter(Boolean)";

/// Close the summary panel beside the list: at 1440 px it takes 330 px of the card, and the cut check is for the card with the room it
/// has without it (with the panel open the columns are at their minimums and the table scrolls sideways by design, issue #380).
/// Returns whether it was open. The page widens over a short slide, so it is read once it is still.
async fn close_panel(a: &Admin) -> Result<bool, String> {
    let open: bool = a.count("[data-testid=toggle-aside].active").await > 0;
    if open {
        a.click("[data-testid=toggle-aside]").await?;
        a.wait_until("the panel to close", "!document.querySelector('[data-testid=toggle-aside].active')").await?;
        a.settled().await?;
    }
    Ok(open)
}

/// Open the list at `width` in `theme` and read it; the panel is closed for the read and opened again whatever the read returns.
async fn on_list(a: &Admin, width: u32, theme: &str) -> Result<(), String> {
    a.resize(width, 900).await?;
    a.set_media(theme == "dark", false).await?;
    a.goto(LIST).await?;
    a.wait_until(
        "the rows of the articles",
        "document.querySelectorAll('[data-testid=item-row]').length >= 6",
    )
    .await?;
    let reopen = width > PHONE && close_panel(a).await?;
    let done = check(a, width, theme).await;
    if reopen {
        a.click("[data-testid=toggle-aside]").await?;
    }
    done
}

async fn check(a: &Admin, width: u32, theme: &str) -> Result<(), String> {
    let at = format!("at {width} px ({theme})");
    if let Some(path) = crate::env::review_shot(&format!("list-look-{theme}-{width}")) {
        a.screenshot(&path).await?;
    }
    let ring: String = a.eval(TITLE_RING).await?;
    if !ring.is_empty() {
        return Err(format!("{at} the page title shows a focus ring ({ring})"));
    }
    // The phone card has no author column: nothing there could show the id, so the script is not run (it would fail "measured nothing").
    let ids: Vec<String> = if width > PHONE { a.eval(IDS).await? } else { vec![] };
    if !ids.is_empty() {
        return Err(format!("{at} a related item shows its id: {ids:?}"));
    }
    let cut: Vec<String> = a.eval(CUT).await?;
    if width > PHONE && !cut.is_empty() {
        let grid: String = a
            .eval("(() => { const r = document.querySelector('[data-testid=item-row]'); return r.getAttribute('style') + ' | ' + getComputedStyle(r).gridTemplateColumns + ' | row ' + r.getBoundingClientRect().width + ' | card ' + document.querySelector('[data-testid=table-card]').getBoundingClientRect().width; })()")
            .await?;
        return Err(format!("{at} the text of a cell is cut off: {cut:?} (grid {grid})"));
    }
    let marks: Vec<String> = a.eval(MARKS).await?;
    if width > PHONE && !marks.is_empty() {
        return Err(format!("{at} a sort mark is not in the same place right of its words: {marks:?}"));
    }
    let buttons: Vec<String> = a.eval(BUTTONS).await?;
    if !buttons.is_empty() {
        return Err(format!("{at} a preview button has no name with its row title: {buttons:?}"));
    }
    Ok(())
}

/// The widest window that shows the list as cards (no author column).
const PHONE: u32 = 600;

const AUTHOR: &str = "/fields/articles/author";

/// The options of the `author` column as the read answered: an error when the read did not succeed, so nothing is written over unknown options.
fn options_read(status: u16, text: &str, data: &Value) -> Result<Value, String> {
    if !(200..=299).contains(&status) {
        return Err(format!("reading the options of the author column: {status} {text}"));
    }
    Ok(data["meta"]["format_options"].clone())
}

/// Turn `show_id` of the `author` column on and return the options it had, so the caller can put them back.
async fn show_id(t: &Target, token: &str) -> Result<Value, String> {
    let r = t.call(Request::new("GET", AUTHOR).token(Some(token))).await;
    let before = options_read(r.status, &r.text, r.data())?;
    let mut options = before.clone();
    options["show_id"] = json!(true);
    put_options(t, token, options).await?;
    Ok(before)
}

async fn put_options(t: &Target, token: &str, options: Value) -> Result<(), String> {
    let r = t.call(Request::new("PATCH", AUTHOR).token(Some(token)).body(json!({"meta": {"format_options": options}}))).await;
    options_written(r.status, &r.text)
}

/// The write of the options as the server answered: only 200..=299 is done; status 0 is a request that never reached the server.
fn options_written(status: u16, text: &str) -> Result<(), String> {
    if !(200..=299).contains(&status) {
        return Err(format!("setting the options of the author column: {status} {text}"));
    }
    Ok(())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin().await.ok_or("no admin token")?;
    let before = show_id(t, &token).await?;
    let done = looks(a).await;
    // The column goes back as it was, also after a failure.
    let back = put_options(t, &token, before).await;
    done?;
    back?;
    Ok("on the content list at 2560, 1440 and 390 px in the light and the dark theme (the author column shows its ids in the tooltip) the title shows no focus ring, no related item shows an id (not read at 390 px: a phone card has no author column), no cell text is cut off on a wide window, every sort mark is in the same place right of its words and every preview button is named with its row title".into())
}

async fn looks(a: &Admin) -> Result<(), String> {
    let (w, h): (u32, u32) = {
        let s: Vec<u32> = a.eval("[innerWidth, innerHeight]").await?;
        (s.first().copied().unwrap_or(1440), s.get(1).copied().unwrap_or(900))
    };
    let mut done = Ok(());
    'all: for width in [2560, 1440, 390] {
        for theme in ["light", "dark"] {
            done = on_list(a, width, theme).await;
            if done.is_err() {
                break 'all;
            }
        }
    }
    // The window and the theme go back as they were, also after a failure.
    a.resize(w, h).await?;
    a.set_media(false, false).await?;
    done
}

pub(crate) async fn list_look(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("list-look", true, d),
        Err(e) => r.record("list-look", false, format!("{e} (at {})", a.path().await)),
    }
}

#[cfg(test)]
mod tests {
    use super::{options_read, options_written, IDS};
    use serde_json::json;

    // No closest test: this file had none, its scripts only ran in the browser (the layout fixture holds the empty-page proof for them).
    #[test]
    fn the_id_check_reads_the_related_column_and_fails_when_it_reads_nothing() {
        assert!(IDS.contains("-c-author") && IDS.contains("measured nothing: no cell with a value on the page"), "{IDS}");
        assert!(IDS.contains("measured nothing: no author cell with a value on the page") && IDS.contains("!cells.some(c => c.author)"), "a list with no author cell measured nothing: {IDS}");
        assert!(!IDS.contains("innerWidth"), "the script no longer depends on the window; the step skips it on a phone: {IDS}");
        assert!(IDS.contains("/#\\d+$/") && IDS.contains("/^\\d+$/"), "an id after a title and a bare id in the author column are faults: {IDS}");
        assert!(IDS.contains("filter(c => c.text)"), "an empty cell is not a measured one");
    }

    // Closest test: the one above (it reads the script); this one runs the read of the column options, which needs no browser.
    #[test]
    fn a_failed_read_of_the_options_is_an_error_and_a_good_one_returns_them() {
        let err = options_read(404, "not found", &json!(null)).unwrap_err();
        assert!(err.contains("404") && err.contains("reading the options"), "{err}");
        let data = json!({"meta": {"format_options": {"template": "{{name}}"}}});
        assert_eq!(options_read(200, "", &data), Ok(json!({"template": "{{name}}"})));
        assert_eq!(options_read(200, "", &json!(null)), Ok(json!(null)));
        // Status 0 is a request that failed before an answer (`Target::call`): it is not a success with no options.
        assert!(options_read(0, "", &json!({})).is_err() && options_read(300, "", &json!({})).is_err());
        assert!(options_written(0, "").unwrap_err().contains("setting the options") && options_written(500, "x").is_err());
        assert!(options_written(200, "").is_ok() && options_written(204, "").is_ok());
    }
}
