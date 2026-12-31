//! Issue #293: the search language of a collection in its settings. The card of a new collection offers "Search language" set to
//! "Any language (whole words)", with a line of help in plain words; the list offers every language by its name (no key, no code), the
//! select starts where the description above it starts and is 44 px high on a phone. Chosen "English" and saved, the list of the
//! card shows "English" after a reload. "Any language" is a choice of the list like every language (review of #293): the list offers
//! all 29, no select of the card has a clear button or a hint in place of a value, the language is drawn in the text colour of the
//! value of "Label items by", and it is full width when no ID type select stands beside it. A long text is
//! still found by its letters only until its "Search by words" switch is on: the field editor offers it off, with a hint that names the
//! language of the collection ("English"); switched on and saved, the list finds "We run every morning" for "running".
//! Pictures of the card at 1440 and 390 px and of the field editor at 1440 and 390 px go to `shots/review-293/`. The closest step is `id-types` (`model/id_types.rs`), which also
//! changes a collection setting through this card; it is about the keys of a collection, so the search language is a file of its own.

mod field;

use crate::driver::Admin;
use crate::target::Target;
use serde_json::{json, Value};
use std::path::Path;

// The step this file defines: it carries its own `run` and runs in the browser.
crate::steps::auto_step!("search-language", 404, |c, r| {
    let Some(a) = c.admin else {
        return r.record("search-language", false, "needs the browser");
    };
    let detail = checked(a, c.target).await;
    a.resize(1280, 800).await.ok();
    match detail {
        Ok(d) => r.record("search-language", true, d),
        Err(e) => r.record("search-language", false, format!("{e} (at {})", a.path().await)),
    }
});

/// The collection this step makes and removes.
const NAME: &str = "posts_293";

/// Where the pictures go.
const SHOTS: &str = "shots/review-293";

/// The settings card, for its pictures at 1440 px.
const CARD: &str = "document.querySelector('[data-testid=collection-settings]')";

/// The search language with its label and help, for the picture on a phone (the whole card is taller than the window there).
const PHONE_PART: &str = "document.querySelector('[data-testid=collection-search-language]')?.closest('.field')";

/// The select of the search language: what it shows, its help, its height, and how far its left and right edges are from the
/// description field's (it is full width: the collection has no ID type to switch).
const SELECT: &str = "(() => { const s = document.querySelector('[data-testid=collection-search-language]'); if (!s) return null; \
  const box = s.closest('.field') || s.parentElement; \
  const d = [...document.querySelectorAll('[data-testid=collection-settings] .span-2')].filter(e => !e.contains(s)).pop(); \
  const [b, r] = [box.getBoundingClientRect(), d.getBoundingClientRect()]; \
  return [s.innerText.trim(), box.innerText.trim(), s.getBoundingClientRect().height, Math.max(Math.abs(b.left - r.left), Math.abs(b.right - r.right))]; })()";

/// The clear buttons and hints in place of a value in the selects of the card: none (review of #293).
const CLEARS: &str = "document.querySelectorAll('[data-testid=collection-settings] .select-clear, [data-testid=collection-settings] .select-placeholder').length";

/// The colour and size of the text of the language select and of the value of the other select of the card ("First text field" in
/// "Label items by"): one style for every select, the default or a chosen language alike.
const VALUE_STYLE: &str = "(() => { const s = document.querySelector('[data-testid=collection-search-language]'); \
  const i = [...document.querySelectorAll('[data-testid=collection-settings] .select-value')].find(e => !s.contains(e)); \
  if (!s || !i) return null; const t = [...s.querySelectorAll('*')].find(e => !e.children.length && e.textContent.trim() === s.innerText.trim()) || s; \
  const a = getComputedStyle(t), b = getComputedStyle(i); return [a.color, a.fontSize, b.color, b.fontSize]; })()";

/// What the select shows for the default language.
const DEFAULT_NAME: &str = "Any language (whole words)";

/// The texts of the options of the open list.
const OPTIONS: &str = "[...document.querySelectorAll('.popover [role=option]')].map(o => [o.dataset.value, o.innerText.trim()])";

/// The select as the card draws it at the width it is open at, checked: it shows `shown`, its help is in plain words, it starts where the
/// description starts and, on a phone, it is at least 44 px high. The card's help sentence, for the report.
async fn select(a: &Admin, shown: &str, phone: bool) -> Result<String, String> {
    a.settled().await?;
    let found: Option<(String, String, f64, f64)> = a.eval(SELECT).await?;
    let (value, field, height, off) = found.ok_or("the card has no search language")?;
    // Like the other selects of the card, it always has a value, so it is not marked as required.
    if field.contains('*') {
        return Err(format!("the search language is marked as required: {field:?}"));
    }
    if value != shown || !field.contains("Search language") || field.contains("model-") {
        return Err(format!("the search language shows {value:?} in {field:?}, not {shown:?}"));
    }
    let technical = ["SQL", "PostgreSQL", "tsvector", "configuration", "simple"];
    if !field.contains("In English") || technical.iter().any(|w| field.contains(w)) {
        return Err(format!("the help of the search language reads {field:?}"));
    }
    if off > 1.0 || (phone && height < 44.0) {
        return Err(format!("the select is {off} px off the description's edges and {height} px high"));
    }
    let clears: usize = a.eval(CLEARS).await?;
    if clears > 0 {
        return Err(format!("{clears} clear buttons or hints in the selects of the card"));
    }
    if field.contains('\u{201c}') || field.contains('\u{201d}') {
        return Err(format!("the help uses curly quotes, the other hints straight ones: {field:?}"));
    }
    let style: Option<(String, String, String, String)> = a.eval(VALUE_STYLE).await?;
    let (color, size, other_color, other_size) = style.ok_or("no value style to compare")?;
    if color != other_color || size != other_size {
        return Err(format!("{shown:?} is drawn {color} {size}, the value of Label items by {other_color} {other_size}"));
    }
    Ok(field)
}

/// The list of languages: every one by its name, English among them, and the default as the empty option.
async fn offered(a: &Admin) -> Result<usize, String> {
    a.click("[data-testid=collection-search-language]").await?;
    a.wait(".popover [role=option]").await?;
    let list: Vec<(String, String)> = a.eval(OPTIONS).await?;
    a.press("Escape").await?;
    let named = |v: &str, t: &str| list.iter().any(|(value, text)| value == v && text == t);
    let bad: Vec<&(String, String)> = list.iter().filter(|(v, t)| t.is_empty() || t == v || t.contains("model-") || v == "simple").collect();
    if list.len() != 29 || !named("", DEFAULT_NAME) || !named("english", "English") || !bad.is_empty() {
        return Err(format!("the list offers {list:?}"));
    }
    Ok(list.len())
}

/// The ids the list of the collection finds for `term`.
async fn found(t: &Target, token: &str, term: &str) -> Vec<i64> {
    let r = t.send(Some(token), "GET", &format!("/items/{NAME}?fields=id&search={term}"), Value::Null).await;
    r.data().as_array().into_iter().flatten().filter_map(|i| i["id"].as_i64()).collect()
}

/// The card at 1440 and 390 px with a picture of each, the list of languages, and English chosen and saved.
async fn card(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    std::fs::create_dir_all(SHOTS).map_err(|e| e.to_string())?;
    a.resize(1440, 900).await?;
    a.goto(&format!("/admin/model/{NAME}")).await?;
    a.wait("[data-testid=collection-search-language]").await?;
    let help = select(a, DEFAULT_NAME, false).await?;
    a.screenshot_of(CARD, Path::new(&format!("{SHOTS}/settings-1440.png"))).await?;
    let count = offered(a).await?;
    a.resize(390, 844).await?;
    select(a, DEFAULT_NAME, true).await?;
    a.screenshot_of(PHONE_PART, Path::new(&format!("{SHOTS}/settings-390.png"))).await?;
    a.resize(1440, 900).await?;
    a.choose("[data-testid=collection-search-language]", "english").await?;
    a.click("[data-testid=collection-settings-save]").await?;
    a.wait_toast("Collection settings saved").await?;
    let stored = t.send(Some(token), "GET", &format!("/collections/{NAME}"), Value::Null).await;
    if stored.data()["meta"]["search_language"] != "english" {
        return Err(format!("after the save the collection says {}", stored.text));
    }
    a.goto(&format!("/admin/model/{NAME}")).await?;
    a.wait("[data-testid=collection-search-language]").await?;
    select(a, "English", false).await?;
    a.screenshot_of(CARD, Path::new(&format!("{SHOTS}/settings-english-1440.png"))).await?;
    // Choosing the default in the list goes back to it.
    a.choose("[data-testid=collection-search-language]", "").await?;
    select(a, DEFAULT_NAME, false).await?;
    a.click("[data-testid=collection-settings-save]").await?;
    a.wait_toast("Collection settings saved").await?;
    let cleared = t.send(Some(token), "GET", &format!("/collections/{NAME}"), Value::Null).await;
    if cleared.data()["meta"]["search_language"] != "simple" {
        return Err(format!("after choosing the default the collection says {}", cleared.text));
    }
    // English again for the rest of the step.
    let english = json!({"meta": {"search_language": "english"}});
    let back = t.send(Some(token), "PATCH", &format!("/collections/{NAME}"), english).await;
    if back.status >= 300 {
        return Err(format!("could not choose English again: {}", back.text));
    }
    Ok(format!("{count} languages offered, help {help:?}"))
}

async fn checked(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let result = async {
        let body = json!({"collection": NAME, "meta": {"id_type": "number"}, "fields": [{"field": "body", "type": "text"}]});
        let made = t.send(Some(&token), "POST", "/collections", body).await;
        let item = t.send(Some(&token), "POST", &format!("/items/{NAME}"), json!({"body": "We run every morning"})).await;
        if made.status >= 300 || item.status >= 300 {
            return Err(format!("could not make the collection: {} {}", made.text, item.text));
        }
        if !found(t, &token, "running").await.is_empty() {
            return Err("\"running\" finds \"We run every morning\" before a language is chosen".into());
        }
        let shown = card(a, t, &token).await?;
        if !found(t, &token, "running").await.is_empty() {
            return Err("a long text whose Search by words switch is off is found by its stem".into());
        }
        let switch = field::switched_on(a, t, &token, NAME).await?;
        let stems = found(t, &token, "running").await;
        if stems.len() != 1 {
            return Err(format!("in English \"running\" finds {stems:?}, not the one item with \"run\""));
        }
        Ok(format!("{shown}; {switch}; in English \"running\" finds the item with \"run\""))
    }
    .await;
    t.drop_collections(&token, &[NAME]).await;
    result
}
