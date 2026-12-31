//! The ID type of a new collection in the admin. The New collection form offers four choices, Random code first and chosen, then
//! Time-ordered code, Generated number and Text you type: the state #985 kept while the choice of the default (keep Random code, or
//! hide it and make Time-ordered code the default) is still open; this step changes with that choice once it is made (the radios
//! came in #286, text keys in #509). Each radio has one line of help
//! under its label (linked by `aria-describedby`, the dot at the first line, 44 px on a phone), in plain words (no "UUID", "v4", "v7"
//! or "index"), on one line in the form's small grey help style, under a one-line hint that names the two that can be swapped later.
//! The hint is built from two placeables, so it is compared without Fluent's isolation marks (issue #1055). A collection made with
//! "Time-ordered code" previews a UUID key, the right panel names its ID type, no chip of its fields is cut off and the ID field's chips
//! end with one "Time-ordered code" chip; on a phone the ID field's second line reads "Item ID · Time-ordered code" on one line. An item
//! made in it gets a version 7 UUID; switched to "Random code" in its settings, the next item gets a version 4 UUID. Pictures of the
//! form and of the page at 1440 and 390 px go to `shots/review-985/`. The closest step is `data-model` (`editor.rs`), which makes
//! collections through the same form with the default type; checking the radios and the page of a v7 collection there would mix two
//! issues in one step, so this is a file of its own.
use crate::driver::{plain, Admin};
use crate::target::{Request, Target};
use serde_json::json;

// The step this file defines: it carries its own `run` and runs in the browser after the data model editor.
crate::steps::auto_step!("id-types", 391, |c, r| {
    let Some(a) = c.admin else {
        return r.record("id-types", false, "needs the browser");
    };
    let detail = checked(a, c.target).await;
    a.resize(1280, 800).await.ok();
    match detail {
        Ok(d) => r.record("id-types", true, d),
        Err(e) => r.record("id-types", false, format!("{e} (at {})", a.path().await)),
    }
});

/// The collection this step makes and removes, named after issue #985, which keeps four ID types until the default is chosen.
const NAME: &str = "id_types_985";

/// Where the pictures go.
const SHOTS: &str = "shots/review-985";

/// The radios of the form: value, label, whether chosen, the help line, and the measures of one radio.
const RADIOS: &str = "[...document.querySelectorAll('[data-testid=collection-id-type-choice] [role=radio]')].map(b => { \
  const d = document.getElementById(b.getAttribute('aria-describedby') || ''), l = b.querySelector('.rd-label'), dot = b.querySelector('.rd-dot'); \
  const r = e => e ? e.getBoundingClientRect() : {top: 0, left: 0, height: 0}; \
  return {value: b.dataset.value, label: l ? l.innerText.trim() : '', on: b.getAttribute('aria-checked') === 'true', help: d ? d.innerText.trim() : '', \
    height: r(b).height, dot_gap: Math.abs((r(dot).top + r(dot).height / 2) - (r(l).top + 10)), help_left: r(d).left - r(l).left, \
    help_lines: d ? Math.round(r(d).height / (parseFloat(getComputedStyle(d).lineHeight) || 18)) : 0, \
    help_style: d ? [getComputedStyle(d).fontSize, getComputedStyle(d).color, getComputedStyle(d).fontWeight].join(' ') : ''}; })";

/// The hint under ID type: its text, its height in lines and its style, the style every help line of the form has.
const HINT: &str = "(() => { const d = document.querySelector('[data-testid=collection-id-type-hint]'); if (!d) return ['', 0, '']; const s = getComputedStyle(d); \
  return [d.innerText.trim(), Math.round(d.getBoundingClientRect().height / (parseFloat(s.lineHeight) || 18)), [s.fontSize, s.color, s.fontWeight].join(' ')]; })()";

#[derive(serde::Deserialize, Debug)]
struct Radio {
    value: String,
    label: String,
    on: bool,
    help: String,
    height: f64,
    dot_gap: f64,
    help_left: f64,
    help_lines: f64,
    help_style: String,
}

/// The words of the four choices in the order of the form (label, help); the two code types say plainly what the code shows (issue #985).
const WORDS: [(&str, &str); 4] = [
    ("Random code", "Shows nothing; best for public pages."),
    ("Time-ordered code", "Sorts by time; shows when made."),
    ("Generated number", "Counts up: 1, 2, 3; shows how many items exist."),
    ("Text you type", "You give each item its ID, like a slug."),
];

/// The hint under ID type, checked: one line that says which types can be swapped later. Its style is the form's help style.
async fn hint(a: &Admin) -> Result<(String, String), String> {
    let (raw, lines, style): (String, f64, String) = a.eval(HINT).await?;
    let text = plain(&raw);
    if text != "Random code and Time-ordered code can be swapped later." || lines > 1.0 {
        return Err(format!("the hint under ID type says {text:?} on {lines} lines"));
    }
    Ok((text, style))
}

/// The radios as the form draws them at the width it is open at, checked against the rules of the issue.
async fn radios(a: &Admin, phone: bool) -> Result<Vec<Radio>, String> {
    let list: Vec<Radio> = a.eval(RADIOS).await?;
    let (_, style) = hint(a).await?;
    if let Some(r) = list.iter().find(|r| r.help_lines > 1.0 || r.help_style != style) {
        return Err(format!("the help of {} is {} lines in {:?}, not one line in the form's help style {style:?}", r.value, r.help_lines, r.help_style));
    }
    let values: Vec<&str> = list.iter().map(|r| r.value.as_str()).collect();
    if values != ["uuid4", "uuid7", "number", "text"] || !list[0].on || list.iter().filter(|r| r.on).count() != 1 {
        return Err(format!("the ID type radios are {list:?}: not uuid4 (chosen), uuid7, number, text"));
    }
    for (r, (label, help)) in list.iter().zip(WORDS) {
        if r.label != label || r.help != help {
            return Err(format!("the radio {} says {:?} / {:?}, not {label:?} / {help:?} (issue #985)", r.value, r.label, r.help));
        }
    }
    let technical = |text: &str| ["UUID", "v4", "v7", "index"].iter().any(|w| text.contains(w));
    for r in &list {
        if technical(&r.label) || technical(&r.help) {
            return Err(format!("the radio {} uses technical words: {:?} / {:?}", r.value, r.label, r.help));
        }
        if r.label.is_empty() || r.help.is_empty() || r.label.contains("model-") || r.help.contains("model-") {
            return Err(format!("the radio {} shows {:?} with the help {:?}", r.value, r.label, r.help));
        }
        if r.dot_gap > 3.0 || r.help_left.abs() > 1.0 {
            return Err(format!("the radio {} has its dot {}px off its first line, its help {}px off its label", r.value, r.dot_gap, r.help_left));
        }
        if phone && r.height < 44.0 {
            return Err(format!("the radio {} is {}px high on a phone (44 px at least)", r.value, r.height));
        }
    }
    Ok(list)
}

/// Make `shots`, the folder of the pictures, and open the New collection form at 1440 px.
pub(super) async fn open_form(a: &Admin, shots: &str) -> Result<(), String> {
    std::fs::create_dir_all(shots).map_err(|e| e.to_string())?;
    a.resize(1440, 900).await?;
    a.goto("/admin/model").await?;
    a.click("[data-testid=new-collection]").await?;
    a.wait("[data-testid=collection-id-type-choice]").await
}

/// Open the form, check the radios at 1440 and 390 px with a picture of each, and make the collection with the time-ordered type.
async fn make(a: &Admin) -> Result<String, String> {
    open_form(a, SHOTS).await?;
    let wide = radios(a, false).await?;
    let (hint, _) = hint(a).await?;
    a.screenshot(std::path::Path::new(&format!("{SHOTS}/new-collection-1440.png"))).await?;
    a.resize(390, 844).await?;
    radios(a, true).await?;
    a.screenshot(std::path::Path::new(&format!("{SHOTS}/new-collection-390.png"))).await?;
    a.resize(1440, 900).await?;
    a.type_into("[data-testid=collection-name]", NAME).await?;
    a.click("[data-testid=collection-id-type-choice-uuid7]").await?;
    a.click("[data-testid=collection-advanced]").await?;
    a.click("[data-testid=collection-preview]").await?;
    a.wait("[data-testid=sql-preview]").await?;
    let sql = a.text("[data-testid=sql-preview]").await?;
    if !sql.contains("\"id\" uuid PRIMARY KEY") {
        return Err(format!("the preview of a time-ordered collection says: {sql}"));
    }
    a.click("[data-testid=collection-create]").await?;
    a.wait("[data-testid=field-row]").await?;
    Ok(format!("the form offers {} with the random code chosen, each with a line of help, under the hint {hint:?}", wide.iter().map(|r| r.label.as_str()).collect::<Vec<_>>().join(", ")))
}

/// The chips of every field: those cut off by any box around them that clips (the table's scroll box, a cell, the card), and the text
/// of the chips of the ID type on the page.
const CHIPS: &str = "(() => { const chips = [...document.querySelectorAll('[data-testid=field-row] .badge')]; if (!chips.length) return [['no field'], []]; \
  const edge = c => { let e = c.parentElement, right = innerWidth; while (e) { if (getComputedStyle(e).overflowX !== 'visible') right = Math.min(right, e.getBoundingClientRect().right); e = e.parentElement; } return right; }; \
  const cut = chips.filter(c => c.getBoundingClientRect().right > edge(c) + 0.5 || c.scrollWidth > c.clientWidth); \
  return [cut.map(c => c.innerText.trim()), [...document.querySelectorAll('[data-testid=badge-id-type]')].map(c => c.innerText.trim())]; })()";

/// What a row of the fields table shows past the edge of its card, with the right panel open (issue #465): a chip, label or button whose
/// right edge is beyond the scroll box or that is clipped by its own box (the hit area a button draws through `::after` is not its text, issue #1168), and whether the table scrolls sideways at all.
const OVERFLOW: &str = "(() => { const box = document.querySelector('[data-testid=fields-table]'); const scroll = box.closest('.dt-scroll') || box; \
  const edge = scroll.getBoundingClientRect().right; \
  const cut = [...box.querySelectorAll('[data-testid=field-row] .badge, [data-testid=field-row] button, [data-testid=field-row] .two-line > span')] \
    .filter(e => e.offsetParent && (e.getBoundingClientRect().right > edge + 0.5 || (e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e, '::after').position !== 'absolute'))).map(e => e.innerText.trim() || e.getAttribute('aria-label') || e.className); \
  const lines = [...box.querySelectorAll('[data-testid=field-phone-line]')].filter(l => l.offsetParent).length; \
  return [cut, scroll.scrollWidth > scroll.clientWidth + 1, lines, scroll.scrollWidth, scroll.clientWidth, getComputedStyle(box.querySelector('.dt-head-row')).gridTemplateColumns]; })()";

/// Whether the wide card has its columns back (issue #465): the type and options cells are drawn (an `offsetParent`), no second line is
/// shown and the card is not marked narrow. A rule that stays on in the wide card would hide the columns: this reads what is drawn.
const WIDE: &str = "(() => { const box = document.querySelector('[data-testid=fields-table]'); const card = box.closest('[data-testid=table-card]'); \
  const drawn = k => [...box.querySelectorAll('.dt-head .dt-cell')].some(c => c.id.endsWith('-th-' + k) && c.offsetParent !== null); \
  const lines = [...box.querySelectorAll('[data-testid=field-phone-line]')].filter(l => l.offsetParent).length; \
  return [drawn('type'), drawn('options'), lines, card.hasAttribute('data-narrow')]; })()";

/// The second line of the ID field on a phone: its text, and its height in lines.
const PHONE_LINE: &str = "(() => { const l = document.querySelector('[data-testid=field-phone-line].keep-line'); if (!l) return null; \
  const h = parseFloat(getComputedStyle(l).lineHeight) || 18; return [l.innerText.trim(), Math.round(l.getBoundingClientRect().height / h)]; })()";

/// The second lines of the fields on a phone whose parts after a " · " or a ", " start with a small letter (issue #458: one case).
const LOWER_PARTS: &str = "[...document.querySelectorAll('[data-testid=field-phone-line]')].map(l => l.innerText.trim()).filter(t => t.split(/ · |, /).some(p => /^[a-z]/.test(p)))";

/// The page of the collection: the right panel names the type, no chip is cut off, the ID field has one chip of its type, and on a phone the
/// second line of the ID field says what it holds on one line; a picture at 1440 and 390 px.
async fn page(a: &Admin) -> Result<String, String> {
    if a.count("[data-testid=toggle-aside].active").await == 0 {
        a.click("[data-testid=toggle-aside]").await?;
    }
    a.wait("[data-testid=aside-collection]").await?;
    let panel = a.text("[data-testid=aside-collection]").await?;
    if !panel.contains("ID type") || !panel.contains("Time-ordered code") || panel.contains("UUID") {
        return Err(format!("the right panel of the collection says: {panel}"));
    }
    // With the right panel open the card is narrower than the columns need: the table takes the two-line layout and nothing is cut off
    // (issue #465). The ID-type chips and the phone line below are read in the wide card, as before.
    a.resize(1440, 900).await?;
    a.settled().await?;
    let (cut, scrolls, lines, ..): (Vec<String>, bool, usize, f64, f64, String) = a.eval(OVERFLOW).await?;
    if !cut.is_empty() || scrolls || lines == 0 {
        return Err(format!("with the right panel open: cut off {cut:?}, scrolls sideways {scrolls}, {lines} second lines shown"));
    }
    a.screenshot(std::path::Path::new(&format!("{SHOTS}/collection-1440-panel.png"))).await?;
    a.click("[data-testid=toggle-aside]").await?;
    a.settled().await?;
    // The panel is closed: the card is wide again, so the table goes back to its columns (a rule left on would hide them unseen).
    let (type_on, options_on, lines, narrow): (bool, bool, usize, bool) = a.eval(WIDE).await?;
    if !type_on || !options_on || lines != 0 || narrow {
        return Err(format!("after the panel closes: type column drawn {type_on}, options column drawn {options_on}, {lines} second lines shown, card narrow {narrow}"));
    }
    // The note column adds 160 px to what the columns need: a card between the two widths takes the two-line layout too, and nothing is cut
    // (issue #465). The Columns menu turns the note on, and off again so the later steps see the usual table.
    a.resize(1200, 900).await?;
    a.settled().await?;
    for _ in 0..2 {
        a.click("[data-testid=columns-menu]").await?;
        a.click("[data-testid=col-toggle-help_text]").await?;
        a.click("[data-testid=columns-done]").await?;
        a.settled().await?;
        let (cut, scrolls, ..): (Vec<String>, bool, usize, f64, f64, String) = a.eval(OVERFLOW).await?;
        if !cut.is_empty() || scrolls {
            return Err(format!("at 1200 px, note column toggled: cut off {cut:?}, scrolls sideways {scrolls}"));
        }
    }
    a.resize(1440, 900).await?;
    a.settled().await?;
    let (cut, id_chips): (Vec<String>, Vec<String>) = a.eval(CHIPS).await?;
    if !cut.is_empty() || id_chips != ["Time-ordered code"] {
        return Err(format!("chips cut off: {cut:?}; chips of the ID type: {id_chips:?}"));
    }
    a.screenshot(std::path::Path::new(&format!("{SHOTS}/collection-1440.png"))).await?;
    // A phone loads the page at its width: the columns are chosen when the page is drawn, so the page is opened again at 390 px.
    a.resize(390, 844).await?;
    a.goto(&format!("/admin/model/{NAME}")).await?;
    a.wait("[data-testid=field-phone-line]").await?;
    a.settled().await?;
    let line: Option<(String, f64)> = a.eval(PHONE_LINE).await?;
    let (text, lines) = line.ok_or("the ID field has no second line on a phone")?;
    let lower: Vec<String> = a.eval(LOWER_PARTS).await?;
    if text != "Item ID · Time-ordered code" || lines > 1.0 || !lower.is_empty() {
        return Err(format!("the ID field's second line on a phone reads {text:?} on {lines} lines; lines with a part in small letters: {lower:?}"));
    }
    a.screenshot(std::path::Path::new(&format!("{SHOTS}/collection-390.png"))).await?;
    // On a phone the row's buttons end inside the card too: nothing is cut and the table does not scroll sideways.
    let (cut, scrolls, _, wide, card, grid): (Vec<String>, bool, usize, f64, f64, String) = a.eval(OVERFLOW).await?;
    if !cut.is_empty() || scrolls {
        return Err(format!("on a phone: cut off {cut:?}, scrolls sideways {scrolls} (content {wide} px, card {card} px, columns {grid})"));
    }
    Ok(format!("the panel names the ID type, no chip is cut off, the phone line reads {text:?}"))
}

/// An item made in the collection gets a UUID of `version`, written as text.
async fn item_key(t: &Target, token: &str, version: char) -> Result<String, String> {
    let made = t
        .call(Request::new("POST", &format!("/items/{NAME}")).token(Some(token)).body(json!({})))
        .await;
    let id = made.data()["id"].as_str().unwrap_or("").to_string();
    if id.len() != 36 || id.chars().nth(14) != Some(version) {
        return Err(format!("an item got the key {:?}, not a version {version} UUID", made.data()["id"]));
    }
    Ok(id)
}

/// The settings of the collection switch it to "Random code" (a number is not offered), and the next item gets a version 4 UUID.
async fn switch(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.resize(1440, 900).await?;
    a.goto(&format!("/admin/model/{NAME}")).await?;
    a.wait("[data-testid=collection-id-type]").await?;
    a.click("[data-testid=collection-id-type]").await?;
    a.wait(".popover [role=option]").await?;
    let offered: Vec<String> = a.eval("[...document.querySelectorAll('.popover [role=option]')].map(o => o.dataset.value)").await?;
    a.press("Escape").await?;
    if offered != ["uuid4", "uuid7"] {
        return Err(format!("the settings offer the ID types {offered:?}, not the two code types"));
    }
    a.choose("[data-testid=collection-id-type]", "uuid4").await?;
    a.click("[data-testid=collection-settings-save]").await?;
    a.wait_toast("Collection settings saved").await?;
    let id = item_key(t, token, '4').await?;
    Ok(format!("switched to the random code in its settings, the next item got {id}"))
}

async fn checked(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let result = async {
        let form = make(a).await?;
        // A field with two flags and a kind, so the phone line of a field has options after a comma (issue #458).
        let body = json!({"field": "stamp_458", "type": "dateTime", "meta": {"required": true, "hidden": true, "kind": ["date-created"]}});
        let made = t.send(Some(&token), "POST", &format!("/fields/{NAME}"), body).await;
        if made.status >= 300 {
            return Err(format!("could not add the stamp field: {}", made.text));
        }
        let shown = page(a).await?;
        let key = item_key(t, &token, '7').await?;
        let switched = switch(a, t, &token).await?;
        Ok(format!("{form}; {shown}; its first item got the key {key}; {switched}"))
    }
    .await;
    t.drop_collections(&token, &[NAME]).await;
    result
}
