//! Issue #1074: on every form page the help text stands under its box, so the label of a field is on its box and the boxes of one row share
//! one line, also a value that is only read (a calculated field) beside a box that is typed in. The new token and new role dialogs are measured
//! open. A page that gives no field, or no field with a help text, fails: the step cannot pass without measuring.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;
use serde_json::json;

crate::steps::auto_step!("form-rows", 395, |c, r| {
    if let Some(admin) = c.admin {
        form_rows(admin, c.target, r).await;
    }
});

const COLLECTION: &str = "row_look";

/// Every field of the page with a control: the distance from its label to its control, the top of its control, its help texts, and whether it is
/// a value that is only read. A control is the first child that is no label, help text or message.
const FIELDS: &str = "(() => { const out = []; for (const f of document.querySelectorAll('.field')) { const kids = [...f.children]; const label = kids.find((k) => k.matches('.label')); const control = kids.find((k) => !k.matches('.label, .description, .error-text, .field-error, .locked-reason')); if (!control) continue; const c = control.getBoundingClientRect(); const fr = f.getBoundingClientRect(); out.push({ id: f.dataset.testid || (label ? label.textContent.trim() : '?'), gap: label ? c.top - label.getBoundingClientRect().bottom : 0, top: c.top, ltop: label ? label.getBoundingClientRect().top : fr.top, ftop: fr.top, left: fr.left, help: kids.some((k) => k.matches('.description')), read: f.classList.contains('read-value') }); } return out; })()";

#[derive(serde::Deserialize)]
struct Seen {
    id: String,
    gap: f64,
    top: f64,
    ltop: f64,
    ftop: f64,
    left: f64,
    help: bool,
    read: bool,
}

/// What a page shows: how many fields, how many with a help text, how many rows hold a value that is only read, and the first fault.
struct Look {
    fields: usize,
    helps: usize,
    read_rows: usize,
    fault: Option<String>,
}

/// Judge the fields of a page: no label stands apart from its box (at most 8 px) or grows out of its field, and two fields that start on one line have boxes that
/// start within 1 px of each other.
fn judge(seen: &[Seen]) -> Look {
    let mut look = Look { fields: seen.len(), helps: seen.iter().filter(|s| s.help).count(), read_rows: 0, fault: None };
    if let Some(s) = seen.iter().find(|s| s.gap > 8.0) {
        look.fault = Some(format!("{:?} has {:.0} px between its label and its box (at most 8): its help text stands above the box", s.id, s.gap));
    }
    if let Some(s) = seen.iter().find(|s| s.ftop - s.ltop > 1.0) {
        look.fault = Some(format!("the label of {:?} starts {:.0} px above its field, over what stands there", s.id, s.ftop - s.ltop));
    }
    for (i, x) in seen.iter().enumerate() {
        for y in seen.iter().skip(i + 1) {
            if (x.ftop - y.ftop).abs() > 2.0 || (x.left - y.left).abs() < 50.0 {
                continue;
            }
            if x.read || y.read {
                look.read_rows += 1;
            }
            let d = (x.top - y.top).abs();
            if d > 1.0 && look.fault.is_none() {
                look.fault = Some(format!("{:?} and {:?} stand in one row and their boxes start {d:.0} px apart", x.id, y.id));
            }
        }
    }
    look
}

/// A form page: where it is, a field to wait for, the button of a dialog to open with a field inside it, and whether the page holds help texts.
struct Page {
    path: &'static str,
    wait: &'static str,
    dialog: Option<(&'static str, &'static str)>,
    helps: bool,
}

const fn page(path: &'static str, wait: &'static str, dialog: Option<(&'static str, &'static str)>, helps: bool) -> Page {
    Page { path, wait, dialog, helps }
}

const FIELD: &str = ".page .field input, .page .field select";
const PAGES: [Page; 6] = [
    page("/admin/settings", FIELD, None, true),
    page("/admin/users/new", FIELD, None, true),
    page("/admin/roles", "[data-testid=new-role]", Some(("[data-testid=new-role]", "[data-testid=role-name]")), false),
    page("/admin/model/articles", FIELD, None, true),
    page("/admin/tokens", "[data-testid=new-token]", Some(("[data-testid=new-token]", "[data-testid=token-create]")), true),
    // The account page has no help text under its boxes: its rows are measured all the same.
    page("/admin/account", FIELD, None, false),
];

/// The closest test is `label_gaps` in `form_inputs` (the item form); it cannot be extended, because it walks the grid of one page and this walks every field of the others.
async fn pages(a: &Admin) -> Result<String, String> {
    let (mut fields, mut helps) = (0, 0);
    for p in PAGES {
        let Page { path: page, wait, dialog, helps: needs_help } = p;
        a.goto(page).await?;
        a.wait(wait).await?;
        if let Some((button, inside)) = dialog {
            a.click(button).await?;
            a.wait(inside).await?;
        }
        a.frames(3).await?;
        let seen: Vec<Seen> = a.eval(FIELDS).await?;
        let look = judge(&seen);
        if let Some(fault) = look.fault {
            return Err(format!("{page}: {fault}"));
        }
        if look.fields == 0 || (needs_help && look.helps == 0) {
            return Err(format!("{page}: {} fields and {} with a help text: nothing was measured", look.fields, look.helps));
        }
        fields += look.fields;
        helps += look.helps;
        if let Some(path) = crate::env::review_shot(&format!("help-under-box-{}", page.trim_start_matches("/admin/").replace('/', "-"))) {
            a.screenshot(&path).await?;
        }
    }
    Ok(format!("{fields} fields ({helps} with help) on {} form pages keep their label within 8 px of their box and their boxes on one line", PAGES.len()))
}

/// The item form with a calculated field (only read) beside a number that is typed in: their boxes start on one line.
async fn read_beside_input(a: &Admin) -> Result<String, String> {
    let done = read_rows(a).await;
    // The 1440 and 390 px sizes go away on every exit, so the steps after this one see the browser as it was.
    let cleared = a.clear_size().await;
    let text = done?;
    cleared?;
    Ok(text)
}

/// The closest test is `label_gaps` in `form_inputs`, which clears the size the same way; it walks the article form, this one a made collection.
async fn read_rows(a: &Admin) -> Result<String, String> {
    a.resize(1440, 900).await?;
    a.goto(&format!("/admin/content/{COLLECTION}/new")).await?;
    a.wait("[data-testid=field-n]").await?;
    a.wait("[data-testid=field-m-value]").await?;
    a.frames(3).await?;
    let look = judge(&a.eval::<Vec<Seen>>(FIELDS).await?);
    if let Some(fault) = look.fault {
        return Err(format!("item form with a read-only value: {fault}"));
    }
    if look.read_rows == 0 {
        return Err("no row holds a value that is only read beside a box: nothing was measured".into());
    }
    if let Some(path) = crate::env::review_shot("read-value-row-1440") {
        a.screenshot(&path).await?;
    }
    if let Some(path) = crate::env::review_shot("read-value-row-390") {
        a.resize(390, 844).await?;
        a.frames(3).await?;
        a.screenshot(&path).await?;
    }
    Ok(format!("a value that is only read shares its line with the box beside it ({} row)", look.read_rows))
}

/// Two cells side by side in the grid `GRID`: the label of the first field is made long enough to wrap onto several lines. A cell is a field, or a
/// wrapper that holds one (the e-mail settings, also in the fieldset that locks one, the collection settings). The answer is the label's height before.
const WRAP: &str = "(() => { const field = (c) => c.matches('.field') ? c : c.querySelector(':scope > .field, :scope > fieldset > .field'); \
    const fs = [...document.querySelectorAll('GRID > *')].map(field).filter(Boolean); for (let i = 0; i + 1 < fs.length; i++) { const [x, y] = [fs[i], fs[i + 1]]; \
    const [rx, ry] = [x.getBoundingClientRect(), y.getBoundingClientRect()]; const l = x.querySelector(':scope > .label'); if (!l || Math.abs(rx.top - ry.top) > 2 || Math.abs(rx.left - ry.left) < 50) continue; \
    const h = l.getBoundingClientRect().height; l.dataset.wrapped = l.textContent; l.textContent = 'A long label that wraps onto several lines in a column of this width, as a translation can make it: ' + l.textContent; return h; } return 0; })()";

/// The pages whose grids are measured with a label that wraps: the page, the grid of two cells to measure, and a control to wait for. They are the
/// grids the issue names: fields only, a field beside an empty cell, wrapped fields, a full-width block among them.
const WRAPPED: [(&str, &str, &str); 4] = [
    ("/admin/users/new", ".page .grid-2", FIELD),
    ("/admin/account", "[data-testid=password-card] .grid-2", "[data-testid=account-new-password]"),
    ("/admin/settings", ".page .grid-2:has(> .setting)", "[data-testid=smtp-host]"),
    ("/admin/model/articles", ".page .grid-2:has([data-testid=collection-label])", "[data-testid=collection-label]"),
];

/// Issue #1324: one label that wraps does not push its box below the box beside it, on every grid of fields. The closest test is `pages` above (it
/// judges the labels as the pages give them); it cannot be extended, because no page has a label that wraps, so this one makes one.
async fn wrapped_label(a: &Admin) -> Result<String, String> {
    a.resize(1440, 900).await?;
    let done = wrapped_rows(a).await;
    let cleared = a.clear_size().await;
    let text = done?;
    cleared?;
    Ok(text)
}

/// Put the label that `WRAP` made long back as it was, so the page can be used again.
const UNWRAP: &str = "(() => { const l = document.querySelector('[data-wrapped]'); l.textContent = l.dataset.wrapped; delete l.dataset.wrapped; return true; })()";

/// On the page that is open: a label of the grid of fields `grid` that wraps leaves the boxes of its row on one line; `name` is
/// the one of the picture. The steps that sign in as
/// somebody else, or turn two-factor sign-in on, call it for the forms that the administrator of this step does not see (issue #2001).
pub(crate) async fn wraps(a: &Admin, name: &str, grid: &str) -> Result<(), String> {
    a.frames(3).await?;
    let before: f64 = a.eval(&WRAP.replace("GRID", grid)).await?;
    if before == 0.0 {
        return Err(format!("no row of two fields in {grid}: nothing was measured"));
    }
    a.frames(3).await?;
    let after: f64 = a.eval("document.querySelector('[data-wrapped]').getBoundingClientRect().height").await?;
    let look = judge(&a.eval::<Vec<Seen>>(FIELDS).await?);
    if after < before * 1.5 {
        return Err(format!("the long label is {after:.0} px high (one line {before:.0} px): it did not wrap, nothing was measured"));
    }
    if let Some(path) = crate::env::review_shot(&format!("wrapped-label-{name}")) {
        a.eval::<bool>("(document.querySelector('[data-wrapped]').scrollIntoView({ block: 'center' }), true)").await?;
        a.screenshot(&path).await?;
    }
    if let Some(fault) = look.fault {
        return Err(format!("a label that wraps onto {after:.0} px: {fault}"));
    }
    a.eval::<bool>(UNWRAP).await?;
    a.frames(3).await
}

async fn wrapped_rows(a: &Admin) -> Result<String, String> {
    for (page, grid, wait) in WRAPPED {
        a.goto(page).await?;
        a.wait(wait).await?;
        wraps(a, page.trim_start_matches("/admin/").replace('/', "-").as_str(), grid).await.map_err(|e| format!("{page}: {e}"))?;
    }
    Ok(format!("a label that wraps beside a short one leaves their boxes on one line on {} form pages", WRAPPED.len()))
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let body = json!({"collection": COLLECTION, "fields": [
        {"field": "n", "type": "integer"},
        {"field": "m", "type": "integer", "meta": {"formula": "n * 2"}}]});
    let outcome = async {
        t.make_collection(&token, body).await?;
        read_beside_input(a).await
    }
    .await;
    t.drop_collections(&token, &[COLLECTION]).await;
    let read = outcome?;
    Ok(format!("{}; {read}; {}", pages(a).await?, wrapped_label(a).await?))
}

pub async fn form_rows(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("form-rows", true, d),
        Err(e) => r.record("form-rows", false, format!("{e} (at {})", a.path().await)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(id: &str, gap: f64, top: f64, left: f64, read: bool) -> Seen {
        Seen { id: id.into(), gap, top, ltop: 100.0, ftop: 100.0, left, help: true, read }
    }

    #[test]
    fn boxes_of_one_row_within_a_pixel_pass() {
        let look = judge(&[s("a", 4.0, 130.0, 10.0, false), s("b", 4.0, 130.5, 400.0, true)]);
        assert!(look.fault.is_none());
        assert_eq!(look.read_rows, 1);
    }

    #[test]
    fn a_box_two_pixels_lower_fails() {
        let look = judge(&[s("a", 4.0, 130.0, 10.0, false), s("b", 4.0, 132.0, 400.0, true)]);
        assert!(look.fault.unwrap().contains("2 px apart"));
    }

    /// Closest existing test: the one below; it holds a label too far from its box, this one a label that has no room of its own (issue #2001).
    #[test]
    fn a_label_that_grows_out_of_its_field_fails() {
        let at = |ltop| judge(&[Seen { ltop, ..s("a", 4.0, 130.0, 10.0, false) }]).fault;
        assert!(at(99.0).is_none());
        assert!(at(78.0).unwrap().contains("22 px above its field"));
    }

    #[test]
    fn a_label_far_from_its_box_fails() {
        assert!(judge(&[s("a", 30.0, 130.0, 10.0, false)]).fault.is_some());
    }
}
