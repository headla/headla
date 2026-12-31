//! Formats and the data model editor (issue #1): the badge and relative-date formats in the table, and
//! the pickers of the field editor with their options and the live preview.

use super::controls::axe_clean;
use crate::driver::Admin;
use crate::target::{Request, Target};

/// The status column shows a badge with its words, an icon and the colour of the value.
pub(crate) async fn badge(a: &Admin) -> Result<String, String> {
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    let seen: Vec<Vec<String>> = a
        .eval("[...document.querySelectorAll('[data-testid=item-row] .badge[data-colour]')].map(b => [b.dataset.code, b.dataset.colour, b.innerText.trim(), String(!!b.querySelector('svg'))])")
        .await?;
    let want = [
        ("published", "green", "Published"),
        ("draft", "grey", "Draft"),
        ("archived", "orange", "Archived"),
    ];
    for (code, colour, words) in want {
        let b = seen
            .iter()
            .find(|b| b[0] == code)
            .ok_or(format!("no {code} badge"))?;
        if b[1] != colour || !b[2].eq_ignore_ascii_case(words) || b[3] != "true" {
            return Err(format!("{code}: {b:?}"));
        }
    }
    Ok(format!(
        "{} badges: published green, draft grey, archived orange, each with its words and an icon",
        seen.len()
    ))
}

/// Switch the column of publication dates on or off in the Columns menu.
async fn toggle_date(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=columns-menu]").await?;
    a.wait("[data-testid=columns-popover]").await?;
    a.click("[data-testid=col-toggle-published_on]").await?;
    a.eval::<bool>("(document.querySelector('.popover-scrim')?.click(), true)")
        .await?;
    a.wait_until(
        "the menu to close",
        "!document.querySelector('[data-testid=columns-popover]')",
    )
    .await
}

/// The date column says how long ago it was.
pub(crate) async fn relative_date(a: &Admin) -> Result<String, String> {
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    // The date column is not one of the first seven: take it from the Columns menu, and put it back.
    toggle_date(a).await?;
    a.wait("[data-testid=th-published_on]").await?;
    let said: Vec<String> = a
        .eval("[...document.querySelectorAll('[data-testid=item-row] .num')].map(c => c.innerText).filter(t => / ago$/.test(t))")
        .await?;
    toggle_date(a).await?;
    let ok = said.iter().all(|t| {
        ["minute", "hour", "day", "month", "year"]
            .iter()
            .any(|u| t.contains(u))
    });
    if said.len() < 4 || !ok {
        let row: String = a.eval("(document.querySelector('[data-testid=item-row]')?.innerText || 'no row').slice(0, 300)").await?;
        return Err(format!("the dates say {said:?}; a row reads {row:?}"));
    }
    Ok(format!(
        "{} publication dates read like \"{}\"",
        said.len(),
        said[0]
    ))
}

/// What the sheet measures (issue #249): the gap above the preview card, how far apart the tops of "In the form" and "In a
/// table" are, how far apart the middles of the form's input and the table's value are, the largest gap from a label to the
/// box under it, and the smallest gap between two switches of the row of switches.
const LAYOUT: &str = r"(()=>{const q=s=>document.querySelector(s),r=e=>e.getBoundingClientRect(),mid=e=>r(e).top+r(e).height/2;
const card=q('[data-testid=field-preview]'),gap=r(card).top-r(card.previousElementSibling).bottom;
const tops=[...card.querySelectorAll('.preview-grid .label')].map(l=>r(l).top);
const box=q('[data-testid=preview-control] input'),cell=q('[data-testid=preview-format]'),value=cell.firstElementChild||cell;
const labels=[...document.querySelectorAll('.modal-body .field > .label')].filter(l=>l.nextElementSibling&&!l.nextElementSibling.matches('.description'));
const below=Math.max(...labels.map(l=>r(l.nextElementSibling).top-r(l).bottom));
const sw=[...document.querySelectorAll('.switch-row button.switch')].map(r);
let apart=1e6;for(let i=1;i<sw.length;i++){if(Math.abs(sw[i].top-sw[i-1].top)<2)apart=Math.min(apart,sw[i].left-sw[i-1].right)}
return [gap,Math.abs(tops[0]-tops[1]),Math.abs(mid(box)-mid(value)),below,apart].map(n=>Math.round(n))})()";

/// The sheet of a new whole-number field lines up (issue #249): the control select names its default, the preview card has the
/// gap of the other groups, the form and the table of the preview stand on one line, every label is as close to its box, and the
/// switches of a row stand apart from each other.
async fn editor_layout(a: &Admin) -> Result<String, String> {
    let control: String = a
        .eval("document.querySelector('[data-testid=field-control]')?.innerText ?? ''")
        .await?;
    if !control.contains("Default (") {
        return Err(format!("the control select reads {control:?}, not the default it gives"));
    }
    a.wait("[data-testid=preview-control] input").await?;
    let m: Vec<i64> = a.eval(LAYOUT).await?;
    let ok = m.len() == 5 && m[0] >= 12 && m[1] <= 1 && m[2] <= 2 && m[3] <= 8 && m[4] >= 24;
    if !ok {
        return Err(format!("the sheet measures [gap above the preview, label tops, middles, label to box, switches apart] = {m:?}"));
    }
    Ok(format!("the control reads {control:?}; the preview is {}px below the options, its form and table on one line, labels at most {}px above their boxes, switches {}px apart", m[0], m[3], m[4]))
}

/// The sheet of a field that is changed is called by the field's label, not its key.
async fn edit_title(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=field-edit-rating]").await?;
    a.wait("[data-testid=field-modal]").await?;
    let title: String = a
        .eval("document.querySelector('[data-testid=field-modal] h2')?.innerText ?? ''")
        .await?;
    a.click("[data-testid=field-modal] .modal-foot .btn-default").await?;
    if title != "Edit field: Rating" {
        return Err(format!("the sheet of the rating field is called {title:?}"));
    }
    Ok(())
}

/// The option of the Currency format is not called "Currency" again, and says under its box what a code looks like (issue #249).
async fn currency_code(a: &Admin) -> Result<(), String> {
    let said: Vec<String> = a
        .eval("(()=>{const f=document.querySelector('[data-testid=format-option-currency]')?.closest('.field');return [f?.querySelector('.label')?.innerText??'',f?.querySelector('.field-note')?.innerText??'']})()")
        .await?;
    if said[0] != "Currency code" || !said[1].contains("EUR or USD") {
        return Err(format!("the currency option reads {said:?}"));
    }
    Ok(())
}

/// The swatch in a colour box is a circle, like the swatches under it and a colour in a table (issue #249).
pub(crate) async fn round_swatch(a: &Admin) -> Result<(), String> {
    let shape: String = a
        .eval("getComputedStyle(document.querySelector('.color-input .color-preview')).borderRadius")
        .await?;
    if shape != "50%" {
        return Err(format!("the swatch of the colour box has corners of {shape}, not a circle"));
    }
    Ok(())
}

/// The pickers of the field editor, their options and the live preview.
pub(crate) async fn editor(a: &Admin, t: &Target) -> Result<String, String> {
    a.goto("/admin/model/articles").await?;
    a.click("[data-testid=new-field]").await?;
    a.type_into("[data-testid=field-name]", "rating").await?;
    a.choose("[data-testid=field-type]", "integer").await?;
    let layout = editor_layout(a).await?;
    a.choose("[data-testid=field-control]", "slider").await?;
    a.type_into("[data-testid=control-option-min]", "1").await?;
    a.type_into("[data-testid=control-option-max]", "5").await?;
    // A format of issue #249 in the live preview: the middle of 1 to 5 as an amount in euros, before the format is changed again.
    a.choose("[data-testid=field-format]", "currency").await?;
    a.wait_until("the currency preview", r"/€\s?3\.00|3,00\s?€/.test(document.querySelector('[data-testid=preview-format]').innerText)").await?;
    currency_code(a).await?;
    a.choose("[data-testid=field-format]", "number-with-unit")
        .await?;
    a.type_into("[data-testid=format-option-unit]", "stars")
        .await?;
    a.wait_until("the live preview", "document.querySelector('[data-testid=preview-control] [role=slider]') && document.querySelector('[data-testid=preview-format]').innerText.includes('3 stars')").await?;
    axe_clean(a, "the field editor with a control and a format").await?;
    a.click("[data-testid=field-save]").await?;
    a.wait_toast("Field saved").await?;
    let token = t.admin().await;
    let r = t
        .call(Request::new("GET", "/fields/articles/rating").token(token.as_deref()))
        .await;
    let meta = r.data()["meta"].clone();
    if meta["control"] != "slider"
        || meta["control_options"]["max"] != 5.0
        || meta["format_options"]["unit"] != "stars"
    {
        return Err(format!("the saved field says {meta}"));
    }
    edit_title(a).await?;
    Ok(format!("{layout}; the sheet of the saved field is called \"Edit field: Rating\"; ") + "a new integer field got the Slider control (1 to 5) and the Number with unit format (\"stars\"); the live preview showed \"€3.00\" for the Currency format, then a slider and \"3 stars\" (the middle of 1 to 5) before saving, axe found nothing, and the API sends it back")
}
