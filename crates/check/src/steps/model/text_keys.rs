//! Issue #509: a collection whose items have keys the person types (the `text` ID type). The New collection form offers "Text you type";
//! the key of the collection is made from the label typed, the Label and Description boxes say what to type, the hint names the two ID types
//! that can be swapped later, the icon is named in words, "Choose icon" is as tall as Create, and the typed colour is in the text font. The
//! form of a new item asks for the key first: an "ID" input on a row of its own and as wide as the name input, marked as needed, with the rule as its help and "Enter an
//! ID" as its hint, as tall as the name input (44 px tall on a phone). A key with a space is refused under the input in plain words; a good
//! key saves the item, its page opens at the key and shows the ID read only. Pictures of the form (top and end) and of the item pages at
//! 1440 and 390 px go to `shots/review-509/`, with the item page of a generated-number and of a time-ordered UUID collection. The closest step is `id-types` (`id_types.rs`), which makes a collection of a code type
//! through the same form; it is near its 300-line limit and does not open the form of an item, so this is a file of its own.

use crate::driver::Admin;
use crate::target::Target;
use serde_json::json;

// The step this file defines: it runs in the browser after the ID types step.
crate::steps::auto_step!("text-keys", 392, |c, r| {
    let Some(a) = c.admin else {
        return r.record("text-keys", false, "needs the browser");
    };
    let detail = checked(a, c.target).await;
    a.resize(1280, 800).await.ok();
    match detail {
        Ok(d) => r.record("text-keys", true, d),
        Err(e) => r.record("text-keys", false, format!("{e} (at {})", a.path().await)),
    }
});

/// The collection this step makes and removes, and the label it is made from.
const NAME: &str = "codes_509";
const LABEL: &str = "Codes 509";

/// A collection of each other ID type of the issue (a generated number, a time-ordered UUID), whose item pages are shot beside the text
/// collection's: the ID type, and what the key of its item looks like.
const OTHERS: [(&str, &str); 2] = [("numbers_509", "number"), ("times_509", "uuid7")];

/// Where the pictures go.
const SHOTS: &str = "shots/review-509";

/// The parts of the New collection form this issue's review looked at.
const SHEET: &str = "(() => { const q = s => document.querySelector(s), h = s => q(s) ? q(s).getBoundingClientRect().height : 0; \
  const ph = s => q(s) ? q(s).placeholder : ''; const font = s => q(s) ? getComputedStyle(q(s)).fontFamily : ''; \
  return {key: q('[data-testid=collection-name]').value, label_hint: ph('[data-testid=collection-label]'), \
    description_hint: ph('[data-testid=collection-description]'), hint: (q('[data-testid=collection-id-type-hint]') || {innerText: ''}).innerText, \
    icon: (q('[data-testid=look-icon-name]') || {innerText: ''}).innerText.trim(), choose: h('[data-testid=icon-picker-open]'), \
    create: h('[data-testid=collection-create]'), hex_font: font('[data-testid=color-custom]'), label_font: font('[data-testid=collection-label]'), ...LINES}; })()";

/// The switches, Advanced and the lines of the sheet (review of #509): the gap between the two switches, the chevron's left edge from the
/// switches', the lines under the head and over the footer, and the contrast of an off switch with the sheet.
const LINES_JS: &str = "const LINES = (() => { const q = s => document.querySelector(s), r = e => e.getBoundingClientRect(); \
  const sw = [...document.querySelectorAll('[data-testid=collection-modal] .modal-body > button.switch')], tracks = sw.map(s => r(s.querySelector('.switch-track'))); \
  const lum = c => { const [x, y, z] = c.match(/[\\d.]+/g).slice(0, 3).map(v => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * x + 0.7152 * y + 0.0722 * z; }; \
  const ratio = (a, b) => { const [h, l] = [lum(a), lum(b)].sort((m, n) => n - m); return (h + 0.05) / (l + 0.05); }; \
  const off = sw.find(s => !s.classList.contains('on')), sheet = getComputedStyle(q('[data-testid=collection-modal]')).backgroundColor; \
  const line = e => { const m = getComputedStyle(e).boxShadow.match(/(-?[\\d.]+)px (-?[\\d.]+)px/); return m ? Math.abs(parseFloat(m[2])) : 0; }; \
  const chevron = q('[data-testid=collection-advanced] svg path') || q('[data-testid=collection-advanced] svg'); \
  const adv = q('[data-testid=collection-advanced]'), pitch = (a, b) => (b.top + b.bottom) / 2 - (a.top + a.bottom) / 2; \
  return {switch_gap: tracks.length > 1 ? tracks[1].top - tracks[0].bottom : -1, advanced_pitch: adv && tracks.length > 1 ? pitch(tracks[1], r(adv)) - pitch(tracks[0], tracks[1]) : 99, chevron_off: chevron ? r(chevron).left - tracks[0].left : 99, \
    head_line: line(q('[data-testid=collection-modal] .modal-head')), foot_line: line(q('[data-testid=collection-modal] .modal-foot')), \
    off_contrast: off ? ratio(getComputedStyle(off.querySelector('.switch-track')).backgroundColor, sheet) : 0}; })();";

#[derive(serde::Deserialize, Debug)]
struct Sheet {
    key: String,
    label_hint: String,
    description_hint: String,
    hint: String,
    icon: String,
    choose: f64,
    create: f64,
    hex_font: String,
    label_font: String,
    switch_gap: f64,
    /// How much farther Advanced stands from the last switch than the switches from each other.
    advanced_pitch: f64,
    chevron_off: f64,
    head_line: f64,
    foot_line: f64,
    off_contrast: f64,
}

/// The key input and the name input of the new item's form: their label, hint, help and needed mark, and their measures.
const FORM: &str = "(() => { const box = f => document.querySelector(`[data-testid=field-box-${f}]`), input = f => document.querySelector(`[data-testid=field-${f}]`); \
  const r = e => e ? e.getBoundingClientRect() : {left: 0, top: 0, height: 0, width: 0}; const id = box('id'), name = box('name'); \
  const label = b => b ? (b.querySelector('label, .label') || {innerText: ''}).innerText.replace('*', '').trim() : ''; \
  return {id_label: label(id), id_help: id ? id.innerText.trim() : '', id_hint: input('id') ? input('id').placeholder : '', \
    id_height: r(input('id')).height, name_height: r(input('name')).height, id_width: r(id).width, name_width: r(name).width, \
    needed: !!(id && id.querySelector('.req')), first: !!id && (!name || r(id).top < r(name).top), \
    head_left: r(document.querySelector('.page-head.sticky')).left, first_button: r(document.querySelector('[data-testid=cancel-item]')).left, \
    pad: parseFloat(getComputedStyle(document.querySelector('.page-head.sticky')).paddingLeft) || 0, \
    cancel: r(document.querySelector('[data-testid=cancel-item]')).width, save: r(document.querySelector('[data-testid=save]').closest('.split-btn') || document.querySelector('[data-testid=save]')).width}; })()";

#[derive(serde::Deserialize, Debug)]
struct Form {
    id_label: String,
    id_help: String,
    id_hint: String,
    id_height: f64,
    name_height: f64,
    id_width: f64,
    name_width: f64,
    needed: bool,
    first: bool,
    head_left: f64,
    first_button: f64,
    pad: f64,
    cancel: f64,
    save: f64,
}

fn shot(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(format!("{SHOTS}/{name}"))
}

/// The New collection form, checked against the review of #509, with pictures of its top and of its end at the width it is open at.
async fn sheet(a: &Admin, width: &str) -> Result<(), String> {
    a.eval::<bool>("(() => { const l = document.querySelector('[data-testid=collection-label]'); (l.closest('.field') || l).scrollIntoView({block: 'end'}); return true; })()").await?;
    a.settled().await?;
    let s: Sheet = a.eval(&format!("(() => {{ {LINES_JS} return {SHEET}; }})()")).await?;
    let words = s.hint.contains("Random code") && s.hint.contains("Time-ordered code");
    if s.key != NAME || s.label_hint.is_empty() || s.description_hint.is_empty() || !words || s.icon != "Folder" {
        return Err(format!("the New collection form reads {s:?}"));
    }
    if (s.choose - s.create).abs() > 0.5 || s.hex_font != s.label_font {
        return Err(format!("Choose icon or the typed colour does not match the form: {s:?}"));
    }
    // The switches stand as close on a phone as on a wide window (their 44 px targets touch), Advanced starts at their edge, lines part the
    // head and the footer from what scrolls under them, and an off switch is seen (3:1).
    let lined = s.head_line >= 1.0 && s.foot_line >= 1.0;
    let even = (0.0..=24.0).contains(&s.switch_gap) && s.advanced_pitch.abs() <= 6.0;
    if !even || s.chevron_off.abs() > 2.0 || !lined || s.off_contrast < 3.0 {
        return Err(format!("the end of the New collection form at {width} px: {s:?}"));
    }
    a.screenshot(&shot(&format!("new-collection-{width}.png"))).await?;
    a.eval::<bool>("(document.querySelector('[data-testid=color-picker-box]').scrollIntoView({block: 'center'}), true)").await?;
    a.settled().await?;
    a.screenshot(&shot(&format!("new-collection-{width}-end.png"))).await?;
    Ok(())
}

/// Make the collection through the New collection form with "Text you type", after pictures of the form at both widths.
async fn make(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    a.resize(1440, 900).await?;
    a.goto("/admin/model").await?;
    a.click("[data-testid=new-collection]").await?;
    a.wait("[data-testid=collection-id-type-choice-text]").await?;
    a.type_into("[data-testid=collection-label]", LABEL).await?;
    let label = a.text("[data-testid=collection-id-type-choice-text] .rd-label").await?;
    if label.trim() != "Text you type" {
        return Err(format!("the text choice reads {label:?}"));
    }
    sheet(a, "1440").await?;
    a.resize(390, 844).await?;
    sheet(a, "390").await?;
    a.resize(1440, 900).await?;
    // Chosen after the lines of the sheet are measured: a note then stands between the two switches (step `single-item-ids`, #1015).
    a.click("[data-testid=collection-id-type-choice-text]").await?;
    // The preview of a text key is checked by `a_text_collection_takes_the_key_it_is_given` (API test), as the form sends the same body.
    a.click("[data-testid=collection-create]").await?;
    a.wait("[data-testid=field-row]").await?;
    let body = json!({"field": "name", "type": "string"});
    let made = t.send(Some(token), "POST", &format!("/fields/{NAME}"), body).await;
    if made.status >= 300 {
        return Err(format!("could not add the name field: {}", made.text));
    }
    Ok(())
}

/// The form of a new item at the width it is open at, checked: the key input comes first on a row of its own, is needed, has its rule as
/// help and "Enter an ID" as hint, is as tall as the name input, and is 44 px tall on a phone.
async fn form(a: &Admin, phone: bool) -> Result<Form, String> {
    a.goto(&format!("/admin/content/{NAME}/new")).await?;
    a.wait("[data-testid=field-id]").await?;
    a.settled().await?;
    let f: Form = a.eval(FORM).await?;
    let help_ok = f.id_help.contains("starting with a letter") && !f.id_help.contains("items-item");
    if f.id_label != "ID" || f.id_hint != "Enter an ID" || !help_ok || !f.needed || !f.first {
        return Err(format!("the key input of a new item is {f:?}"));
    }
    // The key has a row of its own (it comes before the name), one column wide: as wide as the name input, so the two line up.
    let same_width = (f.id_width - f.name_width).abs() <= 1.0;
    if (f.id_height - f.name_height).abs() > 0.5 || !same_width || (phone && f.id_height < 44.0) {
        return Err(format!("the key input does not line up with the form: {f:?}"));
    }
    // On a phone the buttons start at the left edge of the head, as on a saved item, and Cancel is no wider than Save (review of #509).
    let at_edge = (f.first_button - f.head_left - f.pad).abs() <= 2.0;
    if phone && (!at_edge || f.cancel > f.save + 0.5) {
        return Err(format!("the buttons of a new item start {}px into the head or Cancel is wider than Save: {f:?}", f.first_button - f.head_left));
    }
    Ok(f)
}

/// The page of the saved item, open at its key: the name it was saved with, and the ID shown read only (no input).
async fn saved_page(a: &Admin) -> Result<(), String> {
    a.goto(&format!("/admin/content/{NAME}/SKU-1")).await?;
    a.wait("[data-testid=field-name]").await?;
    a.settled().await?;
    let name: String = a.eval("document.querySelector('[data-testid=field-name]').value").await?;
    let id = a.text("[data-testid=field-id-value]").await?;
    let inputs = a.count("input[data-testid=field-id]").await;
    if name != "First code" || id.trim() != "SKU-1" || inputs != 0 {
        return Err(format!("the page of SKU-1 shows the name {name:?}, the ID {id:?} and {inputs} key inputs"));
    }
    Ok(())
}

/// A key with a space is refused under the input; a good one saves the item, whose page opens at its key.
async fn save(a: &Admin) -> Result<String, String> {
    a.type_into("[data-testid=field-id]", "SKU 1").await?;
    a.type_into("[data-testid=field-name]", "First code").await?;
    a.click("[data-testid=save]").await?;
    a.wait("[data-testid=field-id-error]").await?;
    let error = a.text("[data-testid=field-id-error]").await?;
    if error.trim().is_empty() || ["SQL", "JSON", "constraint"].iter().any(|w| error.contains(w)) {
        return Err(format!("a key with a space is refused with {error:?}"));
    }
    a.set_value("[data-testid=field-id]", "SKU-1").await?;
    a.click("[data-testid=save]").await?;
    a.wait_until("the list after the save", &format!("location.pathname !== '/admin/content/{NAME}/new'")).await?;
    saved_page(a).await?;
    Ok(error)
}

/// The page of an item of each other ID type, open at its key, with a picture at 1440 and 390 px: the page shows the name it was made with.
async fn other_pages(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    let mut keys = vec![];
    for (name, id_type) in OTHERS {
        let body = json!({"collection": name, "meta": {"id_type": id_type}, "fields": [{"field": "name", "type": "string"}]});
        let made = t.send(Some(token), "POST", "/collections", body).await;
        let item = t.send(Some(token), "POST", &format!("/items/{name}"), json!({"name": "First of its kind"})).await;
        let id = &item.data()["id"];
        let key = id.as_str().map_or_else(|| id.to_string(), str::to_string);
        if made.status >= 300 || item.status >= 300 {
            return Err(format!("could not make {name} with an item: {} {}", made.text, item.text));
        }
        for (w, h) in [(1440, 900), (390, 844)] {
            a.resize(w, h).await?;
            a.goto(&format!("/admin/content/{name}/{key}")).await?;
            a.wait("[data-testid=field-name]").await?;
            a.settled().await?;
            let shown: String = a.eval("document.querySelector('[data-testid=field-name]').value").await?;
            if shown != "First of its kind" {
                return Err(format!("the page of {name}/{key} shows the name {shown:?}"));
            }
            a.screenshot(&shot(&format!("item-{id_type}-{w}.png"))).await?;
        }
        keys.push(format!("{id_type} {key}"));
    }
    Ok(keys.join(", "))
}

async fn checked(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let result = async {
        make(a, t, &token).await?;
        a.resize(1440, 900).await?;
        let wide = form(a, false).await?;
        a.screenshot(&shot("new-item-1440.png")).await?;
        a.resize(390, 844).await?;
        form(a, true).await?;
        a.screenshot(&shot("new-item-390.png")).await?;
        a.resize(1440, 900).await?;
        let refused = save(a).await?;
        a.screenshot(&shot("item-1440.png")).await?;
        a.resize(390, 844).await?;
        saved_page(a).await?;
        a.screenshot(&shot("item-390.png")).await?;
        let others = other_pages(a, t, &token).await?;
        Ok(format!("the form asks for {:?} first ({} px tall, a row of its own); a key with a space is refused with {refused:?}; SKU-1 saved, opens at its key and shows it read only; item pages of {others}", wide.id_label, wide.id_height))
    }
    .await;
    t.drop_collections(&token, &[NAME, OTHERS[0].0, OTHERS[1].0]).await;
    result
}
