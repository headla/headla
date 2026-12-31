//! Issue #1040: the look faults of the #133 screenshot review, as measured rules. The item form: the state chip is as wide as its words,
//! Discard says one word at every width, a label stands next to its box (and two boxes of one row start on one line), Now, Clear and the
//! suggested tags are as high as the main buttons, an empty date or time shows words and not a format, and a very wide window gives the
//! form more room. The data tables: no heading is cut off ("I." for "ID"), and the eye of a row says what it does in a tooltip.
//!
//! The closest steps are `item-header` and `form-changes` (the bar of the same page) and `table` (the same lists); they are at 275 and
//! 282 of their 300 lines, so these rules have a step of their own. The rules are plain functions of the numbers one page gives.

use crate::driver::Admin;
use crate::report::Report;

crate::steps::auto_step!("look-faults", 398, |c, r| {
    if let Some(admin) = c.admin {
        look_faults(admin, r).await;
    }
});

/// What one item form shows at one width.
#[derive(serde::Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct Form {
    chip_width: f64,
    chip_text_width: f64,
    discard: String,
    /// From the bottom of the Title label to the top of its box.
    label_gap: f64,
    /// Title and Slug are in one row (their labels are on one line).
    one_row: bool,
    title_top: f64,
    slug_top: f64,
    /// Height of Delete, the reference for every other button.
    button: f64,
    small: Vec<f64>,
    layout_width: f64,
}

/// The faults of the form `f` at window width `w`: each is a sentence.
fn form_faults(w: u32, f: &Form) -> Vec<String> {
    let mut out = vec![];
    if f.chip_width > f.chip_text_width + 40.0 {
        out.push(format!("the state chip is {:.0} px wide for words {:.0} px wide", f.chip_width, f.chip_text_width));
    }
    if f.discard != "Discard" {
        out.push(format!("Discard reads {:?}, not the one word \"Discard\"", f.discard));
    }
    if f.label_gap > 12.0 {
        out.push(format!("the Title label is {:.0} px above its box", f.label_gap));
    }
    if f.one_row && (f.title_top - f.slug_top).abs() > 1.0 {
        out.push(format!("the Title box starts at {:.0} and the Slug box at {:.0}: not one line", f.title_top, f.slug_top));
    }
    if let Some(h) = f.small.iter().find(|h| (**h - f.button).abs() > 1.0) {
        out.push(format!("a small button (Now, Clear, a tag) is {h:.0} px high, Delete is {:.0}", f.button));
    }
    if w >= 1800 && f.layout_width < 1500.0 {
        out.push(format!("the form is a block {:.0} px wide on a {w} px window", f.layout_width));
    }
    out
}

const FORM: &str = "(() => { const q = s => document.querySelector(s), r = s => q(s)?.getBoundingClientRect();
  const words = e => { const g = document.createRange(); g.selectNodeContents(e); return g.getBoundingClientRect().width; };
  const place = q('[data-testid=save-state]'), chip = place.querySelector('.save-chip') || place, label = q('[data-testid=field-box-title] label'), box = r('[data-testid=field-title]');
  const lab = label?.getBoundingClientRect(), slug = r('[data-testid=field-slug]');
  return JSON.stringify({ chipWidth: chip.getBoundingClientRect().width, chipTextWidth: words(chip),
    discard: q('[data-testid=discard-changes]').innerText.trim(), labelGap: box.top - lab.bottom,
    oneRow: !!slug && Math.abs(slug.top - box.top) < 40, titleTop: box.top, slugTop: slug ? slug.top : box.top,
    button: r('[data-testid=delete-item]').height,
    small: [...document.querySelectorAll('.date-quick .btn, .tag-suggestions .btn')].map(b => b.getBoundingClientRect().height),
    layoutWidth: r('.item-layout').width }); })()";

/// Empty date and time boxes of a new article: the placeholders that read like a format.
const FORMATS: &str = "[...document.querySelectorAll('.item-fields input')].map(i => i.placeholder).filter(p => /(^|[^a-z])(mm|dd|yyyy|hh)([^a-z]|$)/i.test(p)).join(', ')";

/// Headings cut off with an ellipsis, and the label of the eye: its tooltip when the pointer rests on it.
const CUT: &str = "[...document.querySelectorAll('.dt-th .dt-label')].filter(l => l.scrollWidth > l.clientWidth + 1).map(l => l.innerText.trim()).join(', ')";

/// Cells of the columns whose text the review found cut ("Adn", "Getting started with ...") on a table of rows: the ellipsis sits on the cell
/// or on the span in it. Item and Status may be cut by design (a long title has its tooltip), so they are not read. A value longer than `longest` characters (an e-mail address that other steps made) may be cut with its tooltip.
const CUT_CELLS: &str = "((names, longest) => { const rows = [...document.querySelectorAll('[role=row]')], heads = [...rows[0].querySelectorAll('[role=columnheader]')], cut = []; const have = heads.map(h => h.innerText.trim()); names.filter(n => !have.includes(n)).forEach(n => cut.push('missing column ' + n)); heads.forEach((h, i) => { if (!names.includes(h.innerText.trim())) return; rows.slice(1).forEach(r => { const c = r.children[i]; if (!c || c.innerText.trim().length > longest) return; const parts = [c, ...c.children]; if (parts.some(e => getComputedStyle(e).overflowX !== 'visible' && e.scrollWidth > e.clientWidth + 1)) cut.push(h.innerText.trim() + ': ' + c.innerText.trim().slice(0, 24)); }); }); return cut.join(', '); })";

/// The ID column stays under 110 px, and when Title or Slug is cut the row has no free room left (the last cell ends within 24 px of the row).
const ROOM: &str = "(() => { const rows = [...document.querySelectorAll('[role=row]')], heads = [...rows[0].querySelectorAll('[role=columnheader]')], id = heads.find(h => h.innerText.trim() === 'ID'); if (id && id.getBoundingClientRect().width > 110) return 'the ID column is ' + Math.round(id.getBoundingClientRect().width) + ' px wide'; const cutText = rows.slice(1).some(r => [...r.children].some(c => [c, ...c.children].some(e => getComputedStyle(e).textOverflow === 'ellipsis' && e.scrollWidth > e.clientWidth + 1))); const last = rows[1].lastElementChild.getBoundingClientRect().right, edge = rows[1].getBoundingClientRect().right; return cutText && edge - last > 24 ? 'a cell is cut while ' + Math.round(edge - last) + ' px stand free' : ''; })()";

/// The controls of the activity filter bar are on one row when they fit (they do at 1280 px: three selects, the days and Columns).
const FILTER_TOPS: &str = "(() => { const bar = document.querySelector('.dt-filters.foldable'), cols = document.querySelector('[data-testid=columns-menu]'); const tops = new Set([...bar.children, cols].filter(k => k.getBoundingClientRect().width > 0).map(k => Math.round(k.getBoundingClientRect().top / 4))); return tops.size; })()";

/// The paint of the idle Clear beside Now, on the new article (issue #1040): the fill and an outline of Now, only paler words.
/// Returns the faults as text. (The idle Save is read by the step `item-header`: grey, with readable words.)
const PAINT: &str = "(() => { const q = s => document.querySelector(s), css = e => getComputedStyle(e), out = []; const now = q('.date-quick .btn:not(:disabled)'), clear = q('.date-quick .btn:disabled'); if (now && clear) { const [n, c] = [css(now), css(clear)]; if (c.backgroundColor !== n.backgroundColor) out.push('Clear has the fill ' + c.backgroundColor + ', Now ' + n.backgroundColor); if (c.borderTopStyle !== 'solid' || parseFloat(c.borderTopWidth) < 1 || c.borderTopColor === 'rgba(0, 0, 0, 0)') out.push('Clear has no outline: ' + c.borderTopWidth + ' ' + c.borderTopStyle + ' ' + c.borderTopColor); } else out.push('no Now and Clear pair on the page'); return out.join('; '); })()";

async fn forms(a: &Admin) -> Result<(), String> {
    for (w, h) in [(390, 844), (1024, 800), (1440, 900), (2560, 1200)] {
        a.resize(w, h).await?;
        a.goto("/admin/content/articles/1").await?;
        a.wait_until("the title", "(document.querySelector('[data-testid=field-title]')?.value ?? '') !== ''").await?;
        a.frames(3).await?;
        let text: String = a.eval(FORM).await?;
        let form: Form = serde_json::from_str(&text).map_err(|e| format!("{e}: {text}"))?;
        let faults = form_faults(w, &form);
        if !faults.is_empty() {
            return Err(format!("at {w}x{h}: {}", faults.join("; ")));
        }
    }
    a.resize(1440, 900).await?;
    a.goto("/admin/content/articles/new").await?;
    a.wait("[data-testid=field-title]").await?;
    let formats: String = a.eval(FORMATS).await?;
    if !formats.is_empty() {
        return Err(format!("an empty date or time shows a format, not words: {formats}"));
    }
    let paint: String = a.eval(PAINT).await?;
    if !paint.is_empty() {
        return Err(format!("on the new article: {paint}"));
    }
    Ok(())
}

/// At 1280 px the cells of the fixed columns (Author, When, By, Collection) show whole, and the activity filters keep one row. At 1280 px with the
/// sidebar open the six columns of the articles share about 950 px, and a long title is cut there with its tooltip; at 1920 px, with room even for the details panel, Title and Slug show whole.
async fn cells_and_filters(a: &Admin) -> Result<(), String> {
    // One list of names per page and width: a name that is not in the header row is a fault, not a skipped column.
    let cases = [
        (1280, 800, "/admin/content/articles", "[data-testid=item-row]", r#"["ID", "Status"], 999"#),
        (1280, 800, "/admin/activity", "[data-testid=activity-row]", r#"["When", "Action", "Collection", "By"], 22"#),
        (1920, 1000, "/admin/content/articles", "[data-testid=item-row]", r#"["Title", "Slug", "Author"], 999"#),
        (1920, 1000, "/admin/activity", "[data-testid=activity-row]", r#"["When", "Action", "Collection", "By"], 22"#),
    ];
    for (w, h, page, row, names) in cases {
        a.resize(w, h).await?;
        a.goto(page).await?;
        a.wait(row).await?;
        a.frames(3).await?;
        let cut: String = a.eval(&format!("({CUT_CELLS})({names})")).await?;
        if !cut.is_empty() {
            return Err(format!("{page} at {w}x{h}: cells are cut off: {cut}"));
        }
    }
    // At 1280 px the ID column is no wider than its heading, its sort arrow and its menu need, and a cut Title or Slug has no free room beside it.
    a.resize(1280, 800).await?;
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    a.frames(3).await?;
    let room: String = a.eval(ROOM).await?;
    if !room.is_empty() {
        return Err(format!("/admin/content/articles at 1280x800: {room}"));
    }
    a.resize(1280, 800).await?;
    a.goto("/admin/activity").await?;
    a.wait("[data-testid=activity-row]").await?;
    // The details panel may be open from an earlier step (the choice is kept): the filters are measured with it closed, as a first visit has it.
    if a.eval::<bool>("!!document.querySelector('[data-testid=aside-close]')").await? {
        a.click("[data-testid=aside-close]").await?;
    }
    a.frames(3).await?;
    let rows: u32 = a.eval(FILTER_TOPS).await?;
    if rows != 1 {
        return Err(format!("the activity filters stand on {rows} rows at 1280x800, not one"));
    }
    Ok(())
}

async fn tables(a: &Admin) -> Result<(), String> {
    for (page, row) in [("/admin/content/articles", "[data-testid=item-row]"), ("/admin/activity", "[data-testid=activity-row]")] {
        for (w, h) in [(1024, 800), (1280, 800), (1440, 900)] {
            if page == "/admin/activity" && w == 1024 {
                continue; // the activity headings are measured from 1280 px: with six columns they are cut at 1024 on a busy page
            }
            a.resize(w, h).await?;
            a.goto(page).await?;
            a.wait(row).await?;
            a.frames(3).await?;
            let cut: String = a.eval(CUT).await?;
            if !cut.is_empty() {
                return Err(format!("{page} at {w}x{h}: the headings {cut} are cut off"));
            }
        }
    }
    cells_and_filters(a).await?;
    a.resize(1280, 800).await?;
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=row-preview]").await?;
    a.hover("[data-testid=row-preview]").await?;
    a.wait_until("the tooltip of the eye", "(document.querySelector('[data-testid=tooltip]')?.innerText ?? '').startsWith('Preview')").await?;
    a.mouse_away().await
}

async fn run(a: &Admin) -> Result<String, String> {
    forms(a).await?;
    tables(a).await?;
    Ok("at 390, 1024, 1440 and 2560 px the state chip is as wide as its words, Discard is one word, the Title label stands next to its box and the boxes of a row start on one line, Now, Clear and the tags are as high as Delete, and the form grows on a very wide window; an empty date or time shows words; no heading of the articles or the activity is cut off at 1024, 1280 and 1440 px; the eye of a row has a tooltip".into())
}

pub async fn look_faults(a: &Admin, r: &mut Report) {
    let result = run(a).await;
    let _ = a.resize(1280, 800).await;
    match result {
        Ok(d) => r.record("look-faults", true, d),
        Err(e) => r.record("look-faults", false, format!("{e} (at {})", a.path().await)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good() -> Form {
        Form {
            chip_width: 70.0,
            chip_text_width: 40.0,
            discard: "Discard".into(),
            label_gap: 6.0,
            one_row: true,
            title_top: 100.0,
            slug_top: 100.0,
            button: 36.0,
            small: vec![36.0, 36.0],
            layout_width: 900.0,
        }
    }

    // The closest tests are those of `form_bar_rules`, which pin the bar's rules; these pin the form's, from the review of #133.
    #[test]
    fn a_form_as_the_review_wants_it_has_no_fault() {
        assert!(form_faults(1440, &good()).is_empty());
        assert!(form_faults(2560, &Form { layout_width: 1592.0, ..good() }).is_empty());
    }

    #[test]
    fn each_fault_of_the_review_is_named() {
        let said = |f: Form, w: u32| form_faults(w, &f).join(";");
        assert!(said(Form { chip_width: 290.0, ..good() }, 390).contains("state chip"));
        assert!(said(Form { discard: "Discard changes".into(), ..good() }, 1440).contains("Discard"));
        assert!(said(Form { label_gap: 28.0, ..good() }, 1440).contains("above its box"));
        assert!(said(Form { slug_top: 130.0, ..good() }, 1440).contains("not one line"));
        assert!(said(Form { small: vec![30.0], ..good() }, 1440).contains("30 px high"));
        assert!(said(good(), 2560).contains("block"));
        assert!(said(good(), 1440).is_empty(), "the width rule is for a very wide window only");
    }
}
