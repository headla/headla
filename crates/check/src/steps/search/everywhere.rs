//! Issue #29 in the browser: Ctrl+K opens the global search from a page, a word finds the demo articles that have it with the word marked,
//! the arrow keys choose a hit and Enter opens it; Escape closes the dialog and gives the focus back; a word nobody has says so in a sentence;
//! the page of all results keeps its text in the address. At 1440 and 390 px the hits are 44 px high or more, start at one edge and cut no
//! text, the first hit is chosen at once and every hit has its collection's icon; the header's search box sits in the middle of the bar with a
//! key hint in the admin's font (1440 px), and a phone's header has a 44 px search button and the dialog a close button (`everywhere_look.js`).
//! The page of all results takes the page's width and clears its text with a button, and takes a new text when "All results" is chosen on it. Pictures of the dialog and the page, light theme.

use crate::driver::Admin;

crate::steps::auto_step!("search-everywhere", 401, |c, r| {
    if let Some(admin) = c.admin {
        let outcome = everywhere(admin).await;
        let at = admin.path().await;
        let _ = admin.clear_size().await;
        match outcome {
            Ok(d) => r.record("search-everywhere", true, d),
            Err(e) => r.record("search-everywhere", false, format!("{e} (at {at})")),
        }
    }
});

const DIALOG: &str = "[data-testid=search-dialog]";
const INPUT: &str = "[data-testid=search-input]";
const WORD: &str = "headless";
/// The measures of the search's parts (`header-wide`, `header-phone`, `dialog`, `page`).
const PARTS: &str = include_str!("everywhere_look.js");

/// The faults of one part, as one error.
async fn look(a: &Admin, part: &str) -> Result<(), String> {
    let faults: Vec<String> = a.eval(&format!("(() => {{\n{PARTS}\nreturn searchLook({part:?});\n}})()")).await?;
    if faults.is_empty() {
        Ok(())
    } else {
        Err(format!("{part} at {} px: {}", a.eval::<u32>("innerWidth").await.unwrap_or(0), faults.join("; ")))
    }
}

/// Ctrl+K as the browser sends it to whatever has the focus (it bubbles to the window, where the admin listens).
const CTRL_K: &str = "(() => { const el = document.activeElement || document.body; \
    el.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', code: 'KeyK', ctrlKey: true, bubbles: true, cancelable: true })); return true; })()";

/// Open the dialog with Ctrl+K from the articles list: the focus is in its box.
async fn open(a: &Admin) -> Result<(), String> {
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=item-row]").await?;
    a.eval::<bool>(CTRL_K).await?;
    a.wait(DIALOG).await?;
    a.wait_until("the focus in the search box", "document.activeElement?.dataset?.testid === 'search-input'").await
}

/// Type `word` and wait for the articles' group with every hit marking it.
async fn found(a: &Admin, word: &str) -> Result<usize, String> {
    a.type_into(INPUT, word).await?;
    let marked = format!(
        "(() => {{ const hits = [...document.querySelectorAll('[data-testid=search-group-articles] [data-testid=search-hit]')]; \
         return hits.length > 0 && hits.every(h => [...h.querySelectorAll('mark')].some(m => m.textContent.toLowerCase() === {word:?})); }})()"
    );
    a.wait_until("the articles found with the word marked", &marked).await?;
    Ok(a.count("[data-testid=search-group-articles] [data-testid=search-hit]").await)
}

/// What can be measured of the hits at this width: 44 px high, one left edge, no text cut off, a heading that is a name and not a key.
const LOOK: &str = "(() => { const hits = [...document.querySelectorAll('[data-testid=search-hit]')]; const out = []; \
    const lefts = new Set(hits.map(h => Math.round(h.getBoundingClientRect().left))); if (lefts.size > 1) out.push('hits start at ' + [...lefts]); \
    for (const h of hits) { const r = h.getBoundingClientRect(); if (r.height < 44) out.push('a hit is ' + r.height + ' px high'); \
      for (const t of h.querySelectorAll('span')) if (t.scrollWidth > t.clientWidth + 1) out.push('cut: ' + t.textContent); } \
    for (const n of document.querySelectorAll('.search-group-name')) if (/[_-]/.test(n.textContent) || n.textContent.trim() === '') out.push('heading ' + n.textContent); \
    return out; })()";

/// The first hit is chosen as the hits show; Arrow Down and Arrow Up come back to it (named by the box) and Enter opens its article.
async fn choose_and_open(a: &Admin) -> Result<String, String> {
    look(a, "dialog").await?;
    a.press("ArrowDown").await?;
    a.press("ArrowUp").await?;
    a.wait_until(
        "the first hit chosen again",
        "document.querySelector('[data-testid=search-input]').getAttribute('aria-activedescendant') === 'search-hit-0' \
         && document.getElementById('search-hit-0').classList.contains('active')",
    )
    .await?;
    a.press("Enter").await?;
    a.wait_until("the article open and the dialog closed", "location.pathname.startsWith('/admin/content/articles/') && !document.querySelector('[data-testid=search-dialog]')").await?;
    Ok(a.path().await)
}

/// Escape closes the dialog and the focus goes back to where it was; a word nobody has is said in a sentence.
async fn nothing_and_escape(a: &Admin) -> Result<(), String> {
    open(a).await?;
    a.type_into(INPUT, "zebrafishnowhere").await?;
    a.wait("[data-testid=search-nothing]").await?;
    let said = a.text("[data-testid=search-nothing]").await?;
    if !said.contains("Nothing found for") || !said.contains("zebrafishnowhere") {
        return Err(format!("a word nobody has says {said:?}"));
    }
    a.press("Escape").await?;
    a.wait_until("the dialog closed", "!document.querySelector('[data-testid=search-dialog]')").await?;
    let on: String = a.eval("document.activeElement?.tagName || ''").await?;
    if on == "INPUT" {
        return Err("the focus stayed in a search box after the dialog closed".into());
    }
    Ok(())
}

/// The dialog and the page of all results at one width: measured, and pictured for the review.
async fn at_width(a: &Admin, w: u32) -> Result<usize, String> {
    a.resize(w, if w < 600 { 844 } else { 900 }).await?;
    a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
    open(a).await?;
    let hits = found(a, WORD).await?;
    a.settled().await?;
    let faults: Vec<String> = a.eval(LOOK).await?;
    if !faults.is_empty() {
        return Err(format!("the dialog at {w} px: {faults:?}"));
    }
    look(a, "dialog").await?;
    if let Some(file) = crate::env::review_shot(&format!("search-dialog-light-{w}")) {
        a.screenshot(&file).await?;
    }
    a.click("[data-testid=search-all]").await?;
    a.wait_until("the page of all results with its text", &format!("location.pathname === '/admin/search' && location.search === '?search={WORD}'")).await?;
    a.wait("[data-testid=search-group-articles] [data-testid=search-hit] mark").await?;
    let faults: Vec<String> = a.eval(LOOK).await?;
    if !faults.is_empty() {
        return Err(format!("the page at {w} px: {faults:?}"));
    }
    look(a, "page").await?;
    if let Some(file) = crate::env::review_shot(&format!("search-page-light-{w}")) {
        a.mouse_away().await?;
        a.settled().await?;
        a.screenshot(&file).await?;
    }
    again_from_page(a).await?;
    launcher(a, w).await?;
    Ok(hits)
}

/// "All results" from the dialog while the page of all results is open: the page takes the new text, in its box, its address and its answer
/// (review round 2: the open page kept the old search).
async fn again_from_page(a: &Admin) -> Result<(), String> {
    const OTHER: &str = "zebrafishnowhere";
    a.eval::<bool>(CTRL_K).await?;
    a.wait(DIALOG).await?;
    a.type_into(INPUT, OTHER).await?;
    a.wait("[data-testid=search-dialog] [data-testid=search-nothing]").await?;
    a.click("[data-testid=search-all]").await?;
    let shown = format!(
        "!document.querySelector('[data-testid=search-dialog]') && location.search === '?search={OTHER}' \
         && document.querySelector('[data-testid=search-page-input]').value === '{OTHER}' \
         && (document.querySelector('[data-testid=search-nothing]')?.textContent ?? '').includes('{OTHER}') \
         && !document.querySelector('[data-testid=search-hit]')"
    );
    a.wait_until("the open page of all results with the new text", &shown).await
}

/// "All results" from a page with unsaved changes: the page first asks; "Keep editing" stays with the edit, and "Discard" opens the page of all
/// results with the text in its box and its address (review round 3: the text was lost after the question).
async fn from_unsaved_page(a: &Admin) -> Result<(), String> {
    const MODAL: &str = "[data-testid=confirm-modal]";
    a.goto("/admin/content/articles/1").await?;
    a.wait("[data-testid=field-title]").await?;
    a.type_into("[data-testid=field-title]", " edited").await?;
    for answer in ["confirm-no", "confirm-yes"] {
        a.eval::<bool>(CTRL_K).await?;
        a.wait(DIALOG).await?;
        found(a, WORD).await?;
        a.click("[data-testid=search-all]").await?;
        a.wait(MODAL).await?;
        a.click(&format!("[data-testid={answer}]")).await?;
        a.wait_until("the question closed", &format!("!document.querySelector({MODAL:?})")).await?;
        if answer == "confirm-no" && a.path().await != "/admin/content/articles/1" {
            return Err(format!("\"Keep editing\" left the page for {}", a.path().await));
        }
    }
    let shown = format!(
        "location.pathname === '/admin/search' && location.search === '?search={WORD}' \
         && document.querySelector('[data-testid=search-page-input]')?.value === '{WORD}' \
         && !!document.querySelector('[data-testid=search-group-articles] [data-testid=search-hit] mark')"
    );
    a.wait_until("the page of all results with the text asked before the question", &shown).await
}

/// The clear button of the page empties its box and its address.
async fn clear_page(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=search-page-clear]").await?;
    a.wait_until(
        "the box and the address cleared",
        "document.querySelector('[data-testid=search-page-input]').value === '' && location.search === ''",
    )
    .await
}

/// The way to the search at this width: the header's box, named by its word, in the middle of a wide bar; on a phone a 44 px button in
/// the header's row that opens the dialog, which its close button closes.
async fn launcher(a: &Admin, w: u32) -> Result<(), String> {
    clear_page(a).await?;
    if w >= 600 {
        let name: String = a.eval("document.querySelector('[data-testid=search-launcher]')?.textContent?.trim() || ''").await?;
        if !name.starts_with("Search") {
            return Err(format!("the search button says {name:?}"));
        }
        return if w >= 1280 { look(a, "header-wide").await } else { Ok(()) };
    }
    look(a, "header-phone").await?;
    a.click("[data-testid=search-launcher]").await?;
    a.wait(DIALOG).await?;
    a.click("[data-testid=search-close]").await?;
    a.wait_until("the dialog closed", "!document.querySelector('[data-testid=search-dialog]')").await
}

async fn everywhere(a: &Admin) -> Result<String, String> {
    open(a).await?;
    let hits = found(a, WORD).await?;
    let opened = choose_and_open(a).await?;
    nothing_and_escape(a).await?;
    from_unsaved_page(a).await?;
    let wide = at_width(a, 1440).await?;
    let narrow = at_width(a, 390).await?;
    Ok(format!(
        "Ctrl+K opened the search; {hits} articles marked \"{WORD}\"; the first opened {opened}; a word nobody has said so and Escape closed it; \
         \"All results\" from an unsaved page asked first and kept its text; \
         at 1440 and 390 px {wide} and {narrow} hits were 44 px high on one edge with nothing cut, on the dialog and the page"
    ))
}
