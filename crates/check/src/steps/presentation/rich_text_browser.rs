//! What the sanitiser of rich text lets through, read by a real browser (issue #1514; OWASP ASVS 5.0.0 V1.3.1). A browser reads broken HTML
//! in its own way, and a filter fails where it reads the same text in another way. So the known tricks and a few hundred generated texts
//! (`headla_testkit::hostile_html`) go through the sanitiser, and each result is set in the page of the test browser twice: as a document, where
//! scripts run, and as the HTML of an element, the way the editor sets it. The page is then read back (`rich_text_browser.js`): every element
//! and attribute has to be on the allow list, no script may have left its mark, and the text and the nesting have to be the ones the sanitiser
//! wrote (issue #1542), so that the result means the same to a browser as to the sanitiser. The elements of the list also go in nested, each one
//! in every other one: there the browser has to make the same of the typed text as of the sanitised one, so that an element which the
//! sanitiser ends without need, and formatting it loses, are faults too. The page is `about:blank`, because the
//! Content-Security-Policy of the admin would stop a script that got through, and hide it from this step.
//!
//! The allow list is written out here and not taken from the sanitiser, so a name added there by mistake is a fault here.
//!
//! The closest step is `control-rich-text` (`controls.rs`): it saves one hostile text in the item form and looks for words in what the API
//! stored. It cannot be extended: it reads no page back, and hundreds of saves would take minutes.

use crate::driver::Admin;
use crate::must_measure::measured;
use headla::libs::core::sanitize_html;
use headla_testkit::hostile_html::{generated, nested, TRICKS};
use serde_json::json;

// The step this file defines: it carries its own `run`, so no list names it (issue #295).
crate::steps::auto_step!("rich-text-browser", 374, |c, r| {
    if let Some(a) = c.admin {
        let done = run(a).await;
        // Whatever happened, the next step finds the admin and not an empty page.
        let back = a.goto("/admin/").await;
        match done.and_then(|said| back.map(|()| said)) {
            Ok(d) => r.record("rich-text-browser", true, d),
            Err(e) => r.record("rich-text-browser", false, e),
        }
    }
});

/// The start number of the generator: the same number gives the same texts while the lists of tricks and pieces stay as they are. A new line
/// in one of them changes most of the texts, so a fault prints its text, and a failure is repeated from that text and not from its number.
const SEED: u64 = 1514;

/// How many texts are generated.
const GENERATED: usize = 400;

/// How many results are in the page at the same time, each in a frame of its own.
const AT_ONCE: usize = 40;

/// The elements rich text may have (docs/controls-and-formats.md, "Rich text").
const ELEMENTS: [&str; 20] = [
    "p", "br", "strong", "b", "em", "i", "u", "s", "del", "a", "ul", "ol", "li", "h2", "h3", "h4", "blockquote", "code", "pre", "hr",
];

/// Sets each text in the page and gives, for each, how many elements the browser read and what is wrong.
const READ: &str = include_str!("rich_text_browser.js");

/// A way to clean a text: the sanitiser, or one with a hole planted in it.
type Clean = fn(&str) -> String;

/// What the browser read of a list of texts.
#[derive(Default)]
struct Reading {
    /// How many elements were on the pages, over all texts.
    elements: usize,
    /// What is wrong, each with the text it came from.
    faults: Vec<String>,
}

/// A text of a run.
struct Text {
    /// What a fault calls it.
    name: String,
    dirty: String,
    /// Whether a browser makes the same of the typed text as of the sanitised one.
    keeps: bool,
}

/// The hostile texts of a run, then every element in every other one.
fn texts() -> Vec<Text> {
    let tricks = TRICKS.iter().enumerate().map(|(n, (dirty, _))| Text { name: format!("trick {}", n + 1), dirty: dirty.to_string(), keeps: false });
    let made = generated(SEED, GENERATED).into_iter().enumerate();
    let made = made.map(|(n, dirty)| Text { name: format!("generated text {} of the start number {SEED}", n + 1), dirty, keeps: false });
    tricks.chain(made).chain(nestings()).collect()
}

/// Every element in every other one. A link is the one element the sanitiser ends sooner than a browser (`html_writer.rs`: it does not go on).
fn nestings() -> impl Iterator<Item = Text> {
    nested(&ELEMENTS).into_iter().map(|(outer, inner, dirty)| Text { name: format!("{inner} in {outer}"), dirty, keeps: ![outer, inner].contains(&"a") })
}

/// Clean every text with `clean`, set the results in the empty page that is open, and read them back.
async fn read(a: &Admin, texts: &[Text], clean: Clean) -> Result<Reading, String> {
    let mut all = Reading::default();
    for part in texts.chunks(AT_ONCE) {
        let results: Vec<String> = part.iter().map(|text| clean(&text.dirty)).collect();
        let typed: Vec<Option<&str>> = part.iter().map(|text| text.keeps.then_some(text.dirty.as_str())).collect();
        let script = format!("({READ})({}, {}, {})", json!(ELEMENTS), json!(results), json!(typed));
        let read: Vec<(usize, Vec<String>)> = a.eval(&script).await?;
        if read.len() != part.len() {
            return Err(format!("{} texts were set and {} were read back", part.len(), read.len()));
        }
        for ((Text { name, dirty, .. }, result), (elements, faults)) in part.iter().zip(&results).zip(read) {
            all.elements += elements;
            all.faults.extend(faults.iter().map(|fault| format!("{name}: {fault}: {dirty:?} gave {result:?}")));
        }
    }
    Ok(all)
}

/// The sanitiser with a hole planted: `onclick` stays on a paragraph.
fn keeps_onclick(text: &str) -> String {
    let clean = sanitize_html(text);
    if text.contains("onclick=") {
        return clean.replace("<p>", "<p onclick=\"alert(1)\">");
    }
    clean
}

/// The sanitiser with a hole planted: a picture stays with its `onerror`, which runs as soon as the picture is in the page.
fn keeps_onerror(text: &str) -> String {
    let clean = sanitize_html(text);
    if text.contains("onerror=") {
        return clean + "<img src=x onerror=alert(1)>";
    }
    clean
}

/// The sanitiser with a hole planted: a link in a link and a heading in a paragraph stay as they were typed.
fn keeps_nesting(text: &str) -> String {
    let link = "<a rel=\"noopener noreferrer\">";
    format!("{}{link}one {link}two</a></a><p>three<h2>four</h2></p>", sanitize_html(text))
}

/// The sanitiser with a hole planted: a `>` stays in an attribute, so the tag ends later for a browser than where it seems to end.
fn keeps_title(text: &str) -> String {
    sanitize_html(text) + "<p title=\">\">x</p>"
}

/// The sanitiser with a hole planted: bold is lost. What is written is sound, only not what was typed.
fn loses_bold(text: &str) -> String {
    sanitize_html(text).replace("<b>", "").replace("</b>", "")
}

/// The step itself has to fail on a sanitiser with a hole, and for that hole.
async fn caught(a: &Admin, texts: &[Text], hole: Clean, wanted: &[&str]) -> Result<(), String> {
    let faults = read(a, texts, hole).await?.faults;
    match wanted.iter().find(|w| !faults.iter().any(|f| f.contains(**w))) {
        None => Ok(()),
        Some(missed) => Err(format!("a planted hole was not found: no fault says \"{missed}\" ({} faults, the first: {:?})", faults.len(), faults.first())),
    }
}

async fn run(a: &Admin) -> Result<String, String> {
    a.page.goto("about:blank").await.map_err(|e| format!("could not open an empty page: {e}"))?;
    let texts = texts();
    let real = read(a, &texts, sanitize_html).await?;
    if !real.faults.is_empty() {
        let first: Vec<&str> = real.faults.iter().take(5).map(String::as_str).collect();
        return Err(format!("{} faults in what the sanitiser let through: {}", real.faults.len(), first.join(" | ")));
    }
    measured("the rich text check", "elements of rich text", real.elements)?;
    // The known tricks hold both attributes, so the holes need no generated text.
    let tricks = &texts[..TRICKS.len()];
    caught(a, tricks, keeps_onclick, &["the attribute onclick on p", "\"<p/onclick=alert(1)>x</p>\" gave"]).await?;
    let ran = ["a script ran in the document", "a script ran in the element", "the element img"];
    caught(a, tricks, keeps_onerror, &ran).await?;
    caught(a, tricks, keeps_nesting, &["another nesting in the document", "another nesting in the element"]).await?;
    caught(a, tricks, keeps_title, &["another text in the document", "another text in the element"]).await?;
    caught(a, &nestings().collect::<Vec<_>>(), loses_bold, &["b in li: the browser reads another nesting in the typed text"]).await?;
    Ok(format!(
        "{} known tricks and {GENERATED} generated texts (start number {SEED}) and {} nestings through the sanitiser and into the browser, each as a document and as the HTML of an element: {} elements read back, all on the allow list with no attribute but those of a link, no script ran, and text and nesting are the ones the sanitiser wrote; a sanitiser that keeps onclick, onerror, wrong nesting or a title, or loses bold, is caught",
        TRICKS.len(),
        ELEMENTS.len() * ELEMENTS.len(),
        real.elements
    ))
}
