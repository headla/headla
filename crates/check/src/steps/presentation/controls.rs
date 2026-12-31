//! Field controls and formats in the admin (issue #1): the dropdown with colours, Markdown with its
//! Write and Preview tabs (the step is in `markdown.rs`), tags, rich text, the badge and relative-date formats, and the pickers of the data
//! model editor with their live preview. Each step does what a person does and reads what the
//! page shows; axe-core runs on the pages with the new controls and must find nothing.

use super::formats;
use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use crate::wait::until;
use serde_json::{json, Value};
use std::time::Duration;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[
    crate::steps::StepInfo::new("control-dropdown", 310),
    crate::steps::StepInfo::new("control-markdown", 320),
    crate::steps::StepInfo::new("control-tags", 330),
    crate::steps::StepInfo::new("control-rich-text", 340),
    crate::steps::StepInfo::new("format-badge", 350),
    crate::steps::StepInfo::new("format-relative-date", 360),
    crate::steps::StepInfo::new("field-editor", 370),
];

/// Put `text` in a text area the way typing does (the app sees an `input` event).
pub(super) async fn fill(a: &Admin, selector: &str, text: &str) -> Result<(), String> {
    a.wait(selector).await?;
    let js = format!(
        "(()=>{{const t=document.querySelector({selector:?});const s=Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,'value').set;s.call(t,{text:?});t.dispatchEvent(new Event('input',{{bubbles:true}}));return true}})()"
    );
    a.eval::<bool>(&js).await.map(|_| ())
}

/// The article with this slug, from the API (waits until it is there).
pub(super) async fn article(t: &Target, slug: &str) -> Result<Value, String> {
    let token = t.admin().await;
    until("the saved article", Duration::from_secs(15), || async {
        let r = t
            .call(
                Request::new("GET", &format!("/items/articles?filter[slug][_eq]={slug}"))
                    .token(token.as_deref()),
            )
            .await;
        r.data().get(0).cloned()
    })
    .await
}

/// Take the article away again, so the steps that count items find what they expect.
pub(super) async fn remove(t: &Target, article: &Value) {
    let token = t.admin().await;
    let id = article["id"].as_i64().unwrap_or(0);
    t.call(Request::new("DELETE", &format!("/items/articles/{id}")).token(token.as_deref()))
        .await;
}

/// Axe on the page as it is; what it finds, as text.
pub(crate) async fn axe_clean(a: &Admin, what: &str) -> Result<(), String> {
    a.settled().await?;
    let found = a.axe().await?;
    if found.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "axe found on {what}: {}",
            found
                .iter()
                .map(|v| v.describe())
                .collect::<Vec<_>>()
                .join(" | ")
        ))
    }
}

/// The dropdown of the status field has a colour for each choice, always with its words.
async fn dropdown(a: &Admin) -> Result<String, String> {
    a.goto("/admin/content/articles/new").await?;
    a.wait("[data-testid=field-status]").await?;
    a.click("[data-testid=field-status]").await?;
    a.wait(".popover [role=option][data-value=published]")
        .await?;
    let listed: Vec<Vec<String>> = a
        .eval("[...document.querySelectorAll('.popover [role=option]')].map(o => [o.dataset.value, o.querySelector('.lb-label')?.innerText || '', o.querySelector('.lb-dot')?.getAttribute('style') || ''])")
        .await?;
    let want = [
        ("published", "Published", "var(--green)"),
        ("draft", "Draft", "var(--gray-5)"),
        ("archived", "Archived", "var(--orange)"),
    ];
    for (value, words, dot) in want {
        let row = listed
            .iter()
            .find(|r| r[0] == value)
            .ok_or(format!("no option {value}"))?;
        if row[1] != words || !row[2].contains(dot) {
            return Err(format!(
                "{value}: words {:?}, dot {:?}; wanted {words:?} and {dot}",
                row[1], row[2]
            ));
        }
    }
    a.click(".popover [role=option][data-value=archived]")
        .await?;
    a.wait_until(
        "the chosen state",
        "document.querySelector('[data-testid=field-status]').innerText.includes('Archived')",
    )
    .await?;
    Ok("the status dropdown lists Published (green), Draft (grey) and Archived (orange), each as a coloured dot before its words; choosing Archived shows it in the field".into())
}

/// Tags are words: added by typing or from the suggestions, lower case, and kept when the item is saved.
async fn tags(a: &Admin, t: &Target) -> Result<String, String> {
    a.goto("/admin/content/articles/new").await?;
    a.type_into("[data-testid=field-tags-input]", "Rust")
        .await?;
    a.press("Enter").await?;
    a.click("[data-testid=field-tags-suggest-guide]").await?;
    let listed = "[...document.querySelectorAll('[data-testid^=field-tags-remove-]')].map(b => b.getAttribute('aria-label')).join('|')";
    let both = format!("{listed} === 'Remove rust|Remove guide'");
    if let Err(e) = a.wait_until("the two tags", &both).await {
        let html: String = a.eval("(document.querySelector('[data-testid=field-tags]')?.parentElement?.outerHTML || 'no tags field').slice(0, 700)").await?;
        return Err(format!("{e}: {html}"));
    }
    a.type_into("[data-testid=field-title]", "Tagged").await?;
    a.set_value("[data-testid=field-slug]", "self-test-tags")
        .await?;
    a.click("[data-testid=save]").await?;
    let saved = article(t, "self-test-tags").await?;
    let stored = saved["tags"].clone();
    remove(t, &saved).await;
    if stored != json!(["rust", "guide"]) {
        return Err(format!("the stored tags are {stored}"));
    }
    Ok("typed Rust and pressed Enter, took the suggestion guide: two chips, lower case; saved, the API holds [\"rust\", \"guide\"]".into())
}

/// A rich text field: the toolbar, typing, and what the server keeps of hostile markup.
async fn rich_text(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin().await;
    t.add_article_field(token.as_deref(), json!({"field": "summary", "type": "text", "meta": {"control": "rich-text"}}))
        .await?;
    a.goto("/admin/content/articles/new").await?;
    a.wait("[data-testid=field-summary-area]").await?;
    axe_clean(a, "the item form with every control").await?;
    // The pictures of the link flow show clean text; the hostile markup is put in the area after them, because the
    // test writes it into the page itself (the server sanitises it on save, and the page would show a broken image).
    let set_area = |html: &str| format!("(()=>{{const e=document.querySelector('[data-testid=field-summary-area]');e.innerHTML={html:?};e.dispatchEvent(new Event('input',{{bubbles:true}}));return true}})()");
    a.eval::<bool>(&set_area("<p>Hello <b>world</b></p>")).await?;
    let linked = super::rich_text_link::flow(a).await?;
    let hostile = "<p>Hello <b>world</b></p><p><a href=\"https://example.com/docs\">Docs</a></p><img src=x onerror=\"window.__rt=1\"><script>window.__rt=2</script><a href=\"javascript:window.__rt=3\">x</a>";
    a.eval::<bool>(&set_area(hostile)).await?;
    a.type_into("[data-testid=field-title]", "Rich").await?;
    a.set_value("[data-testid=field-slug]", "self-test-rich")
        .await?;
    a.click("[data-testid=save]").await?;
    let saved = article(t, "self-test-rich").await?;
    let kept = saved["summary"].as_str().unwrap_or("").to_string();
    remove(t, &saved).await;
    let bad = ["<img", "<script", "onerror", "javascript"]
        .iter()
        .any(|w| kept.contains(w));
    if bad || !kept.contains("<b>world</b>") {
        return Err(format!("the server kept {kept:?}"));
    }
    if !kept.contains("<a href=\"https://example.com/docs\"") {
        return Err(format!("the link made in the form is not kept: {kept:?}"));
    }
    Ok(format!("the rich text toolbar and area pass axe; {linked}; hostile markup typed into the area is stored as {kept:?}, with the link"))
}

/// What the page reported as an error (a panic of the admin, say), to follow a failure.
fn reported(a: &Admin) -> String {
    match a.console_errors().first() {
        Some(first) => format!("; the page reported: {first}"),
        None => String::new(),
    }
}

/// The control and format steps, in the main browser, signed in.
pub(crate) async fn controls(a: &Admin, t: &Target, r: &mut Report) {
    macro_rules! step {
        ($name:literal, $run:expr) => {
            match $run.await {
                Ok(d) => r.record($name, true, d),
                Err(e) => r.record($name, false, format!("{e}{}", reported(a))),
            }
        };
    }
    step!("control-dropdown", dropdown(a));
    step!("control-markdown", super::markdown::markdown(a));
    step!("control-tags", tags(a, t));
    step!("control-rich-text", rich_text(a, t));
    step!("format-badge", formats::badge(a));
    step!("format-relative-date", formats::relative_date(a));
    step!("field-editor", formats::editor(a, t));
}
