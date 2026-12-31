//! The edits of the link form of the rich text control (issue #431), on the area the rich text step fills: a link keeps the bold of
//! its words and is one step of Undo and Redo; a selection outside the area puts the link at its end; a selection across the edge of
//! a link never makes a link inside a link and loses no word, even when other words are typed for it; Update changes the address of
//! a link; Enter on Cancel cancels, Enter in the address box applies; Escape closes the form and goes no further (the shortcuts of
//! the page never see it).
//!
//! The closest test is `flow` in `rich_text_link.rs`, which makes, opens and removes a link in this form. It cannot be extended:
//! these cases would take that file over 300 lines, so they are its second part, run at its end.

use crate::driver::Admin;

const AREA: &str = "[data-testid=field-summary-area]";
const PANEL_GONE: &str = "!document.querySelector('[data-testid=field-summary-link-panel]')";

/// Put `html` in the area, as typed text (an input event follows), outside the history of the edits.
async fn fill(a: &Admin, html: &str) -> Result<(), String> {
    let js = format!("(()=>{{const e=document.querySelector('{AREA}');e.innerHTML={html:?};e.dispatchEvent(new Event('input',{{bubbles:true}}));return true}})()");
    a.eval::<bool>(&js).await.map(|_| ())
}

/// Select from the `from` character of the first text of `start` to the `to` character of the first text of `end` (selectors).
async fn select(a: &Admin, start: &str, from: u32, end: &str, to: u32) -> Result<(), String> {
    let js = format!("(()=>{{const t=s=>[...document.querySelector(s).childNodes].find(n=>n.nodeType===3);const r=document.createRange();\
        r.setStart(t({start:?}),{from});r.setEnd(t({end:?}),{to});const s=getSelection();s.removeAllRanges();s.addRange(r);return true}})()");
    a.eval::<bool>(&js).await.map(|_| ())
}

/// Open the link form, give it the address `address` (in place of what it holds) and apply it.
async fn link(a: &Admin, address: &str) -> Result<(), String> {
    a.click("[data-testid=field-summary-link]").await?;
    a.wait("[data-testid=field-summary-link-panel]").await?;
    a.set_value("[data-testid=field-summary-link-address]", address).await?;
    a.click("[data-testid=field-summary-link-apply]").await?;
    a.wait_until("the link form closes", PANEL_GONE).await
}

/// Wait until `test` (a script) is true of the area; the fault says what the area holds.
async fn holds(a: &Admin, what: &str, test: &str) -> Result<(), String> {
    let js = format!("(()=>{{const area=document.querySelector('{AREA}');return {test};}})()");
    if let Err(e) = a.wait_until(what, &js).await {
        let html: String = a.eval(&format!("document.querySelector('{AREA}').innerHTML")).await?;
        return Err(format!("{e}; the area holds {html:?}"));
    }
    Ok(())
}

/// Bold words keep their bold in the link; Undo takes the link away and Redo puts it back.
async fn bold_and_undo(a: &Admin) -> Result<(), String> {
    fill(a, "<p>Hello <b>world</b></p>").await?;
    select(a, &format!("{AREA} p"), 0, &format!("{AREA} b"), 5).await?;
    link(a, "https://example.com/bold").await?;
    holds(a, "the link keeps the bold of its words", "!!area.querySelector('a[href=\"https://example.com/bold\"] b')").await?;
    a.click("[data-testid=field-summary-undo]").await?;
    holds(a, "Undo takes the link away and keeps the bold", "!area.querySelector('a') && !!area.querySelector('b')").await?;
    a.click("[data-testid=field-summary-redo]").await?;
    holds(a, "Redo puts the link back", "!!area.querySelector('a[href=\"https://example.com/bold\"] b')").await
}

/// A selection outside the area puts the link at the end of the area, with the words typed for it.
async fn outside(a: &Admin) -> Result<(), String> {
    fill(a, "<p>First</p><p>Last words</p>").await?;
    a.eval::<bool>("(()=>{const l=document.querySelector('label');const r=document.createRange();r.selectNodeContents(l);const s=getSelection();s.removeAllRanges();s.addRange(r);return true})()").await?;
    a.click("[data-testid=field-summary-link]").await?;
    a.wait("[data-testid=field-summary-link-panel]").await?;
    a.set_value("[data-testid=field-summary-link-address]", "https://example.com/end").await?;
    a.set_value("[data-testid=field-summary-link-text]", "The end").await?;
    a.click("[data-testid=field-summary-link-apply]").await?;
    a.wait_until("the link form closes", PANEL_GONE).await?;
    holds(a, "the link is at the end of the area", "[...area.querySelectorAll('a')].pop()?.getAttribute('href') === 'https://example.com/end' && area.innerText.trim().endsWith('The end') && area.innerText.startsWith('First')").await
}

/// A selection from before a link into it makes one link of the selected words, never a link inside a link, and every word stays;
/// Update changes its address.
async fn across_and_update(a: &Admin) -> Result<(), String> {
    fill(a, "<p>Read <a href=\"https://example.com/old\">the guide</a> today</p>").await?;
    select(a, &format!("{AREA} p"), 2, &format!("{AREA} a"), 3).await?;
    link(a, "https://example.com/across").await?;
    holds(a, "no link inside a link", "!area.querySelector('a a') && area.querySelectorAll('a').length === 1 && !!area.querySelector('a[href=\"https://example.com/across\"]') && area.innerText.replace(/\\s+/g, ' ').trim() === 'Read the guide today'").await?;
    select(a, &format!("{AREA} a"), 0, &format!("{AREA} a"), 1).await?;
    a.click("[data-testid=field-summary-link]").await?;
    a.wait("[data-testid=field-summary-link-remove]").await?;
    a.set_value("[data-testid=field-summary-link-address]", "https://example.com/updated").await?;
    a.click("[data-testid=field-summary-link-apply]").await?;
    a.wait_until("the link form closes", PANEL_GONE).await?;
    holds(a, "Update changes the address and keeps the words", "area.querySelectorAll('a').length === 1 && area.querySelector('a').getAttribute('href') === 'https://example.com/updated' && area.innerText.replace(/\\s+/g, ' ').trim() === 'Read the guide today'").await
}

/// A selection across a link edge with other words typed for it: only the selected words are replaced, and the words of the old link
/// that were not selected stay as plain text (review of #431: they were lost).
async fn across_with_new_words(a: &Admin) -> Result<(), String> {
    fill(a, "<p>Read <a href=\"https://example.com/old\">the guide</a></p>").await?;
    select(a, &format!("{AREA} p"), 2, &format!("{AREA} a"), 2).await?;
    a.click("[data-testid=field-summary-link]").await?;
    a.wait("[data-testid=field-summary-link-panel]").await?;
    a.set_value("[data-testid=field-summary-link-address]", "https://example.com/x").await?;
    a.set_value("[data-testid=field-summary-link-text]", "X").await?;
    a.click("[data-testid=field-summary-link-apply]").await?;
    a.wait_until("the link form closes", PANEL_GONE).await?;
    holds(a, "only the selected words are replaced, the rest of the old link stays as plain text", "area.querySelectorAll('a').length === 1 && area.querySelector('a').getAttribute('href') === 'https://example.com/x' && area.querySelector('a').textContent === 'X' && area.innerText.replace(/\\s+/g, ' ').trim() === 'ReXe guide'").await
}

/// Enter on Cancel cancels; Enter in the address box applies; Escape on a button of the form closes it and reaches no shortcut.
async fn keys(a: &Admin) -> Result<(), String> {
    fill(a, "<p>Keys</p>").await?;
    select(a, &format!("{AREA} p"), 4, &format!("{AREA} p"), 4).await?;
    a.click("[data-testid=field-summary-link]").await?;
    a.wait("[data-testid=field-summary-link-panel]").await?;
    a.set_value("[data-testid=field-summary-link-address]", "https://example.com/cancel").await?;
    a.eval::<bool>("(()=>{document.querySelector('[data-testid=field-summary-link-cancel]').focus();return true})()").await?;
    a.press("Enter").await?;
    a.wait_until("Enter on Cancel closes the form", PANEL_GONE).await?;
    holds(a, "Enter on Cancel makes no link", "!area.querySelector('a')").await?;
    a.click("[data-testid=field-summary-link]").await?;
    a.wait("[data-testid=field-summary-link-panel]").await?;
    a.eval::<bool>("(()=>{window.__escapes=0;window.addEventListener('keydown',e=>{if(e.key==='Escape')window.__escapes++;});\
        document.querySelector('[data-testid=field-summary-link-cancel]').focus();return true})()").await?;
    a.press("Escape").await?;
    a.wait_until("Escape closes the form", PANEL_GONE).await?;
    if a.eval::<u32>("window.__escapes").await? != 0 {
        return Err("Escape in the link form reached the shortcuts of the page (it would close the panel that holds the form)".into());
    }
    a.click("[data-testid=field-summary-link]").await?;
    a.wait("[data-testid=field-summary-link-panel]").await?;
    a.type_into("[data-testid=field-summary-link-address]", "https://example.com/enter").await?;
    a.press("Enter").await?;
    a.wait_until("Enter in the address box applies", PANEL_GONE).await?;
    holds(a, "Enter in the address box makes the link", "!!area.querySelector('a[href=\"https://example.com/enter\"]')").await
}

/// The edits of the link form. Returns what they showed, for the report.
pub(super) async fn flow(a: &Admin) -> Result<String, String> {
    bold_and_undo(a).await?;
    outside(a).await?;
    across_and_update(a).await?;
    across_with_new_words(a).await?;
    keys(a).await?;
    Ok("a link keeps the bold of its words and is one step of Undo and Redo; a selection outside the text puts it at the end; a selection across a link edge makes one link of the selected words, never one inside another, and keeps the words it did not select; Update changes the address; Enter on Cancel cancels and in the address box applies; Escape stays in the form".into())
}
