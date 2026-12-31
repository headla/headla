//! Issue #1033: the tokens table at 1440 px in English and Arabic, with names in Latin and Arabic letters. The table fits its
//! card in each language; every heading, value and name is whole; a name of two words is on one line and a longer one goes on on the next, in the
//! direction of its own script. A date column is as wide as the widest date drawn in it, and the columns are measured again when a font arrives. On a
//! phone every label and value but a long name is on one line. The closest step is `look-914` (`ui/look_914`): it measures this table too, but
//! in English only, with the names the steps before it left, and it holds the faults of many screens; this one makes its own tokens and opens a
//! browser for each language. The pictures are at 1440 and 390 px.

use crate::steps::prelude::*;
use crate::steps::ui::a11y::open_still;

crate::steps::auto_step!("tokens-names", 926, |c, r| {
    match checked(c.target, c.base).await {
        Ok(d) => r.record("tokens-names", true, d),
        Err(e) => r.record("tokens-names", false, e),
    }
});

/// A name longer than the column has room for on one line.
const LONG: &str = "Nightly backup of the media library in Frankfurt";
/// The longest name the other steps give a token.
const LATIN: &str = "Website build";
/// The names of the tokens this step makes: Latin, Arabic ("the site's server") and the long one.
const NAMES: [&str; 3] = [LATIN, "خادم الموقع", LONG];

/// The role of the long token, wider than the role column has to be: it is whole too, on two lines when the other columns fill the card.
const LONG_ROLE: &str = "Content administrator";

const LANGUAGES: [&str; 2] = ["en", "ar"];

/// What the table shows: how far it scrolls sideways, the names, the headings and cells that are cut, the names on more than one line, the names
/// that do not read in the direction of their script or have a line that does not start at the edge the column starts at.
const LOOK: &str = "(() => { const card = document.querySelector('.dt-scroll'), cut = e => e.scrollWidth > e.clientWidth + 1; \
    const names = [...document.querySelectorAll('[data-testid=token-row] .note-wrap:has(bdi)')], rtl = t => /[\\u0600-\\u06ff]/.test(t); \
    const cells = [...document.querySelectorAll('[data-testid=token-row] > .dt-cell:not(.dt-select)')], text = e => e.textContent.trim(); \
    const lines = e => { const r = document.createRange(); r.selectNodeContents(e); return new Set([...r.getClientRects()].map(b => Math.round(b.top))).size; }; \
    const look = { tracks: getComputedStyle(document.querySelector('.dt-head-row')).gridTemplateColumns + ' of ' + card.clientWidth + ' mins ' + [...document.querySelectorAll('.dt-th')].map(h => h.dataset.min).join(' '), aside: card.scrollWidth - card.clientWidth, seen: names.map(text), role: cells.some(c => text(c) === 'Content administrator'), \
      cut: [...document.querySelectorAll('.dt-head-row .dt-label'), ...cells].filter(c => cut(c) || [...c.children].some(cut)).map(text), \
      long: names.filter(n => lines(n) > 1).map(text), turned: names.filter(n => (getComputedStyle(n.querySelector('bdi') || n).direction === 'rtl') !== rtl(n.textContent)).map(text), \
      astray: names.filter(n => { const r = document.createRange(), page = getComputedStyle(document.body).direction, c = n.getBoundingClientRect(); r.selectNodeContents(n); \
        return [...r.getClientRects()].some(b => Math.abs(page === 'rtl' ? c.right - b.right : b.left - c.left) > 1); }).map(text) }; \
    return look; })()";

/// The cells of the phone's cards that take more than one line, all but the names: their label or their value wraps.
const CARDS: &str = "[...document.querySelectorAll('[data-testid=token-row] > .dt-cell:not(.dt-select):not(.dt-filler)')].filter(c => !c.querySelector('.note-wrap bdi') && c.getBoundingClientRect().height > 36 && !(c.querySelector('.moment') && [...c.querySelectorAll('.moment-half')].every(h => h.getBoundingClientRect().height < 24))).map(c => c.dataset.label + ': ' + c.textContent.trim())";

/// The moments of the phone's cards that leave the card's padding of 16 px (issue #1519).
const MOMENTS: &str = "[...document.querySelectorAll('[data-testid=token-row] .moment')].filter(m => { const row = m.closest('[data-testid=token-row]').getBoundingClientRect(), b = m.getBoundingClientRect(); \
    return b.left < row.left + 16 - 1 || b.right > row.right - 16 + 1; }).map(m => m.textContent.trim())";

/// How far from the start of the card the box of a row is drawn, on the right in Arabic.
const BOX_AT: &str = "getComputedStyle(document.querySelector('[data-testid=token-row] .dt-check'), '::before').marginInlineStart";

/// The narrowest the end column gets, as the page worked it out from its text.
const MEASURED: &str = "+document.querySelector('[data-testid=th-expires]').dataset.min";

/// The width the widest moment of the language takes in the end column (each month's name in turn, a day of two digits), drawn by the cell itself
/// in its own figures; 0 when the table shows no moment with a month's name.
const WIDEST_MOMENT: &str = "(() => { const m = [...document.querySelectorAll('[data-testid=token-row] [id$=-c-expires] .moment')].find(m => m.querySelector('.moment-half + .moment-half')); if (!m) return 0; \
    const day = m.firstElementChild.firstChild, before = day.data, look = m.style.cssText; \
    const write = new Intl.DateTimeFormat(document.documentElement.lang, { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' }); \
    const months = [...Array(12).keys()].map(n => write.formatToParts(new Date(Date.UTC(2026, n, 28))).find(p => p.type === 'month').value), now = months.find(n => before.includes(n)); if (!now) return 0; \
    m.style.cssText = 'flex: none; width: max-content'; \
    const widths = months.map(n => { day.data = before.replace(/(?<!\\d)\\d(?!\\d)/, '28').replace(now, n); return m.getBoundingClientRect().width; }); \
    day.data = before; m.style.cssText = look; return Math.max(...widths); })()";
/// Where the parts of every date with a clock in the table are drawn (issue #1361): the left edge of the day, the month, the clock and the zone,
/// each found in the text nodes of the date.
const MOMENT_PARTS: &str = "[...document.querySelectorAll('[data-testid=token-row] .moment')].filter(m => m.querySelector('.moment-half + .moment-half')).map(m => { \
    const nodes = []; const walk = document.createTreeWalker(m, NodeFilter.SHOW_TEXT); while (walk.nextNode()) nodes.push(walk.currentNode); \
    const text = nodes.map(n => n.data).join(''), left = (re) => { const hit = re.exec(text); if (!hit) return null; let at = hit.index, n = 0; \
      while (at >= nodes[n].data.length && n < nodes.length - 1) { at -= nodes[n].data.length; n++; } \
      const r = document.createRange(); r.setStart(nodes[n], at); r.setEnd(nodes[n], at + 1); return r.getBoundingClientRect().left; }; \
    return { text, isolated: [m, ...m.querySelectorAll('.moment-half')].every(e => getComputedStyle(e).unicodeBidi === 'isolate'), day: left(/[\\d\\u0660-\\u0669]+/), month: left(/[\\u0600-\\u06ff]+/), clock: left(/[\\d\\u0660-\\u0669]+[:\\u066b][\\d\\u0660-\\u0669]+/), zone: left(/[A-Z]{3,}[+\\d:]*\\s*$/) }; })";

const SCRIPTS: [(&str, &str); 2] = [("en", "[A-Za-z]"), ("ar", "[\\u0600-\\u06ff]")];

/// A heading and every date with a clock are drawn in the letters of the language (a month's name): `lang` is set before the page is redrawn.
fn drawn_in(script: &str) -> String {
    format!("(() => {{ const own = /{script}/, h = [...document.querySelectorAll('.dt-head-row .dt-label')], \
      m = [...document.querySelectorAll('[data-testid=token-row] .moment')].filter(m => m.querySelector('.moment-half + .moment-half')); \
      return h.length > 0 && m.length > 0 && h.some(e => own.test(e.textContent)) && m.every(e => own.test(e.textContent)); }})()")
}

/// The padding of a date's cell at the end of a row.
const DATE_PADDING: f64 = 16.0 + 12.0;

/// Load a wider cut of every font the page may be drawn in, as a slow first visit does after the table is there.
const WIDER_FONT: &str = "(() => { const names = getComputedStyle(document.body).fontFamily.split(',').map(f => f.trim().replace(/[\"']/g, '')); \
    for (const name of names.filter(f => !f.startsWith('-') && f !== 'sans-serif')) { \
      const f = new FontFace(name, \"url('/admin/fonts/InterVariable.woff2')\", { weight: '100 900', sizeAdjust: '140%' }); document.fonts.add(f); f.load(); } \
    return true; })()";

/// Make the tokens (each ends at a moment with seconds, as a picked day does, so the end column has one) and use the first, so the table has a moment; the path of each token and role made goes in `made`, also when a later one fails.
async fn make(t: &Target, admin: &str, names: &[&str], made: &mut Vec<String>) -> Result<(), String> {
    for &name in names {
        let role = match name {
            LONG => long_role(t, admin, made).await?,
            _ => headla::libs::core::AUTHENTICATED_ROLE.to_string(),
        };
        let new = Request::new("POST", "/tokens").token(Some(admin));
        let r = t.call(new.body(json!({"name": name, "role": role, "expires": "2090-12-28T17:29:59Z"}))).await;
        match r.data()["id"].as_str() {
            Some(id) if r.status == 201 => made.push(format!("/tokens/{id}")),
            _ => return Err(format!("the token {name:?} was not made: {}", r.status)),
        }
        if name == LATIN {
            let used = Request::new("GET", "/items/site_settings").token(r.data()["secret"].as_str());
            let status = t.call(used).await.status;
            if status != 200 {
                return Err(format!("the new token could not read: {status}"));
            }
        }
    }
    Ok(())
}

/// Make the role of the long token; its path goes in `made`, before the path of its token.
async fn long_role(t: &Target, admin: &str, made: &mut Vec<String>) -> Result<String, String> {
    let new = Request::new("POST", "/roles").token(Some(admin));
    let r = t.call(new.body(json!({"name": LONG_ROLE}))).await;
    match r.data()["id"].as_str() {
        Some(id) if r.status == 200 => {
            made.push(format!("/roles/{id}"));
            Ok(id.to_string())
        }
        _ => Err(format!("the role {LONG_ROLE:?} was not made: {}", r.status)),
    }
}

/// A picture of the tokens page at the width of the window, when the run names a folder.
async fn picture(a: &Admin, width: u32, tag: &str) -> Result<(), String> {
    match crate::env::review_shot(&format!("tokens-names-{width}-{tag}")) {
        Some(file) => a.screenshot(&file).await,
        None => Ok(()),
    }
}

/// Wait until the page is in the language `tag` and still again: new letters bring a font, after which the columns are measured again (issue #1890). The looks at the page before the new language do not count as still.
async fn in_language(a: &Admin, tag: &str) -> Result<(), String> {
    let script = SCRIPTS.iter().find(|(t, _)| *t == tag).map_or("", |(_, s)| s);
    let there = format!("document.documentElement.lang === '{tag}' && ({}) && delete window.__still", drawn_in(script));
    a.wait_until(&format!("the tokens in {tag}"), &there).await.map_err(|e| format!("{e}; did an earlier step leave the account a language?"))?;
    a.settled().await
}

/// The wide table in the language `tag`.
async fn wide(a: &Admin, tag: &str) -> Result<(), String> {
    open_still(a, "/admin/tokens").await?;
    in_language(a, tag).await?;
    picture(a, 1440, tag).await?;
    let look: Value = a.eval(LOOK).await?;
    let list = |key: &str| -> Vec<String> { serde_json::from_value(look[key].clone()).unwrap_or_default() };
    let missing: Vec<&str> = NAMES.into_iter().filter(|n| !list("seen").iter().any(|s| s == n)).collect();
    // Other steps leave tokens too: only the names of this step are known to be short.
    let wrapped: Vec<String> = list("long").into_iter().filter(|n| n != LONG && NAMES.contains(&n.as_str())).collect();
    if look["role"] != true {
        return Err(format!("the tokens at 1440 px in {tag}: the role {LONG_ROLE:?} is not shown"));
    }
    let aside = look["aside"].as_f64().unwrap_or(f64::MAX);
    if aside > 1.0 || !(missing.is_empty() && wrapped.is_empty() && ["cut", "turned", "astray"].iter().all(|k| list(k).is_empty())) {
        return Err(format!(
            "the tokens at 1440 px in {tag} (columns {}): scrolls sideways by {aside} px, names not shown {missing:?}, short names on two lines {wrapped:?}, cut {:?}, names in the wrong direction {:?}, names away from the start of their column {:?}",
            look["tracks"].as_str().unwrap_or_default(),
            list("cut"),
            list("turned"),
            list("astray")
        ));
    }
    Ok(())
}

/// The end column is measured in the figures its cells are drawn in: as wide as the widest moment and the padding, no more and no less.
async fn date_column(a: &Admin, tag: &str) -> Result<(), String> {
    let (least, widest): (f64, f64) = (a.eval(MEASURED).await?, a.eval(WIDEST_MOMENT).await?);
    // The column keeps 28 px for the seconds of an end (":59"), which a moment on the minute does not use: the measure is that much more than the cell's text, up to 2 px less.
    let spare = least - widest - DATE_PADDING;
    if widest == 0.0 || !(-2.0..=30.0).contains(&spare) {
        return Err(format!("the tokens at 1440 px in {tag}: the widest moment is {widest} px wide and its cell has {DATE_PADDING} px of padding, but the column was measured for {least} px"));
    }
    Ok(())
}

/// The columns are measured again when a font arrives after the table was drawn.
async fn font_arrives(a: &Admin) -> Result<(), String> {
    let before: f64 = a.eval(MEASURED).await?;
    a.eval::<bool>(WIDER_FONT).await?;
    a.wait_until("the date column to follow a font that arrives late", &format!("{MEASURED} > {before} * 1.2"))
        .await
}

async fn phone(a: &Admin, tag: &str) -> Result<(), String> {
    a.resize(390, 844).await?;
    open_still(a, "/admin/tokens").await?;
    in_language(a, tag).await?;
    picture(a, 390, tag).await?;
    let wrapped: Vec<String> = a.eval(CARDS).await?;
    let box_at: String = a.eval(BOX_AT).await?;
    if box_at != "16px" {
        return Err(format!("the tokens at 390 px in {tag}: the box of a row starts {box_at} from the card's edge, not 16px"));
    }
    if !wrapped.is_empty() {
        return Err(format!("the tokens at 390 px in {tag}: a label or a value takes two lines: {wrapped:?}"));
    }
    let wrong: Vec<String> = a.eval(MOMENTS).await?;
    if !wrong.is_empty() {
        return Err(format!("the tokens at 390 px in {tag}: a moment leaves the card's padding: {wrong:?}"));
    }
    Ok(())
}

/// In Arabic the page runs from the right: the day stands to the right of its month, and the clock stands to the left of its month and the zone to the left of the clock, at the left end (issue #1361).
/// The date and its two halves are isolated, so no text beside them can change that order.
async fn moment_order(a: &Admin) -> Result<(), String> {
    let all: Vec<Value> = a.eval(MOMENT_PARTS).await?;
    crate::steps::activity::moment_isolated::judge(&all, "the tokens table")
}

async fn holds(a: &Admin, tag: &str) -> Result<(), String> {
    a.goto("/admin/").await?;
    a.sign_in("admin@example.com", crate::password::demo()).await?;
    wide(a, tag).await?;
    if tag == "ar" {
        moment_order(a).await?;
    }
    date_column(a, tag).await?;
    font_arrives(a).await?;
    phone(a, tag).await?;
    if tag == "ar" {
        moment_order(a).await?;
    }
    Ok(())
}

async fn in_each_language(base: &str) -> Result<(), String> {
    for tag in LANGUAGES {
        let a = Admin::open_in_language(base, 1440, 900, tag).await?;
        let seen = holds(&a, tag).await;
        a.close().await;
        seen?;
    }
    Ok(())
}

/// Run `look` with the tokens `names` in place, then revoke them. Whatever failed, the making too, no live token stays for the steps after this one,
/// and a token that could not be revoked is a fault of its own.
async fn with_tokens(
    t: &Target,
    admin: &str,
    names: &[&str],
    look: impl AsyncFnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let mut made = vec![];
    let done = match make(t, admin, names, &mut made).await {
        Ok(()) => look().await,
        Err(e) => Err(e),
    };
    let removed = crate::clean::remove(t, admin, made).await;
    crate::clean::all(done, [removed])
}

async fn checked(t: &Target, base: &str) -> Result<String, String> {
    let admin = t.admin_token().await?;
    // A role keeps its name for itself: one a killed run left would refuse this one.
    let role = crate::clean::Names { roles: &[LONG_ROLE], ..crate::clean::Names::NONE };
    crate::clean::leftovers(t, &admin, role).await?;
    with_tokens(t, &admin, &NAMES, async || in_each_language(base).await).await?;
    Ok("in English and Arabic the tokens table fits its card at 1440 px with every heading, value and name whole, the date column as wide as its widest date; a long name goes on on the next line, in the direction of its script; the columns follow a font that arrives late; in Arabic the day of a date stands to the right of its month and the clock stands left of the month and the zone left of the clock; at 390 px only a long name takes two lines".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `the_files_step_passes_on_a_fresh_server_and_leaves_no_collection_behind` (`files/api.rs`); it cannot be extended,
    // because it runs a step that passes, and this one fails between two tokens.
    #[tokio::test]
    async fn a_token_that_cannot_be_made_leaves_none_of_the_others_live() {
        let (target, _) = crate::runner::local().await.unwrap();
        let admin = target.admin_token().await.unwrap();
        let no_name = with_tokens(&target, &admin, &[LATIN, ""], async || Ok(())).await;
        assert!(no_name.unwrap_err().contains("was not made"));
        let list = Request::new("GET", "/tokens").token(Some(&admin));
        let list = target.call(list).await;
        let mine: Vec<&Value> = list.data().as_array().unwrap().iter().filter(|r| r["name"] == LATIN).collect();
        assert_eq!(mine.len(), 1, "the first token was made");
        assert_eq!(mine[0]["status"], "revoked");
    }
}
