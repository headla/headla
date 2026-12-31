//! Issue #511: every button and link of the admin has an accessible name, and every icon-only button shows a tooltip with that name on
//! hover and on keyboard focus. The step walks every page of the accessibility sweep and fails on a button or link with no name, on an
//! icon-only button with no `aria-label` or with a native `title` (a second tooltip), then checks the tooltip of the preview button of
//! a row (it names its row), of a header button reached by Tab, Escape, and a phone width (a tap shows none, the keyboard does). With
//! `HEADLA_CHECK_SHOTS` it saves the tooltips in light and dark at 1440 px and light at 390 px. The closest step is `tooltip`
//! (`ui/tips.rs`, the tooltip of a table cell); it covers the cell tooltip, this one the buttons, so it is a file of its own.

use super::a11y::{open_still, PAGES};
use crate::driver::Admin;

crate::steps::auto_step!("icon-names", 406, |c, r| {
    let Some(a) = c.admin else {
        return r.record("icon-names", false, "needs the browser");
    };
    let done = match run(a).await {
        Ok(d) => signed_out(c.base).await.map(|n| format!("{d}; {n} icon-only buttons on the pages before sign-in")),
        Err(e) => Err(e),
    };
    // The window and the colour scheme go back on every path.
    let _ = a.clear_size().await;
    let _ = a.set_media(false, false).await;
    match done {
        Ok(d) => r.record("icon-names", true, d),
        Err(e) => r.record("icon-names", false, format!("{e} (at {})", a.path().await)),
    }
});

/// The visible buttons and links that have no accessible name (no label, no text, no image text, no value): what each one is.
const NAMELESS: &str = "(() => { const seen = (e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(e).visibility !== 'hidden'; }; \
    const named = (e) => { if ((e.getAttribute('aria-label') || '').trim()) return true; \
      const by = e.getAttribute('aria-labelledby'); if (by && by.split(/\\s+/).some((i) => (document.getElementById(i)?.textContent || '').trim())) return true; \
      if ((e.textContent || '').trim() || (e.getAttribute('value') || '').trim()) return true; \
      return [...e.querySelectorAll('img[alt]')].some((i) => i.alt.trim()); }; \
    return [...document.querySelectorAll('button, a[href], [role=button], [role=link]')].filter(seen).filter((e) => !e.closest('[aria-hidden=true]')).filter((e) => !named(e)) \
      .map((e) => e.tagName.toLowerCase() + '[' + (e.dataset.testid || e.className || e.id) + ']'); })()";

/// The visible icon-only buttons that have no label, or a native `title` as well.
const ICON_FAULTS: &str = "[...document.querySelectorAll('.icon-btn, .icon-tip')].filter((e) => e.getBoundingClientRect().width > 0) \
    .filter((e) => !(e.getAttribute('aria-label') || '').trim() || e.hasAttribute('title')).map((e) => e.dataset.testid || e.className)";

/// The tooltip now: its words, whether it is whole, inside the window, clear of the button `sel`, and the label of the button.
fn tip_of(sel: &str) -> String {
    format!("(() => {{ const t = document.querySelector('[data-testid=tooltip]'); const b = document.querySelector({sel:?}); if (!t || !b) return null; \
        const r = t.getBoundingClientRect(), q = b.getBoundingClientRect(); \
        return {{ text: t.innerText, label: b.getAttribute('aria-label'), whole: t.scrollWidth <= t.clientWidth + 1 && t.scrollHeight <= t.clientHeight + 1, \
          inside: r.left >= 0 && r.right <= innerWidth && r.top >= 0 && r.bottom <= innerHeight, \
          clear: r.bottom <= q.top + 1 || r.top >= q.bottom - 1 || r.right <= q.left + 1 || r.left >= q.right - 1, \
          key: /^[a-z0-9]+([-_.][a-z0-9]+)+$/.test(t.innerText.trim()) }}; }})()")
}

/// Wait for the tooltip of the button `sel` and check it: it says the label, it is whole, inside the window and off the button.
async fn tip_checked(a: &Admin, sel: &str) -> Result<serde_json::Value, String> {
    a.wait_until(
        "the tooltip of the button",
        &format!("({}) !== null", tip_of(sel)),
    )
    .await?;
    let t: serde_json::Value = a.eval(&tip_of(sel)).await?;
    if !t["text"].as_str().zip(t["label"].as_str()).is_some_and(|(text, label)| !label.trim().is_empty() && text.starts_with(label)) {
        return Err(format!("the tooltip of {sel} says {} but the button is named {}", t["text"], t["label"]));
    }
    if t["whole"] != true || t["inside"] != true || t["clear"] != true || t["key"] != false {
        return Err(format!("the tooltip of {sel} is cut off, outside the window, over its button or a key name: {t}"));
    }
    Ok(t)
}

/// Save a picture of the tooltip on the screen when the run asks for pictures.
async fn shot(a: &Admin, name: &str) -> Result<(), String> {
    match crate::env::review_shot(name) {
        Some(path) => a.screenshot(&path).await,
        None => Ok(()),
    }
}

/// The pages the accessibility sweep has not: the media library (icon-only buttons in its grid and its details) and the pages before
/// sign-in (their eye button of the password box).
const MORE: [&str; 1] = ["/admin/files"];

/// The pages before sign-in, in a browser that has not signed in: names and labels as on every other page.
async fn signed_out(base: &str) -> Result<usize, String> {
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    let mut icons = 0;
    for path in ["/admin/", "/admin/forgot-password"] {
        let done = async {
            a.goto(path).await?;
            a.wait("[data-testid=login-card], .auth-split").await?;
            check_page(&a, path).await
        }
        .await;
        match done {
            Ok(n) => icons += n,
            Err(e) => {
                a.close().await;
                return Err(e);
            }
        }
    }
    a.close().await;
    Ok(icons)
}

/// The names of one open page: the icon-only buttons it has.
async fn check_page(a: &Admin, path: &str) -> Result<usize, String> {
    let nameless: Vec<String> = a.eval(NAMELESS).await?;
    if !nameless.is_empty() {
        return Err(format!("{path}: buttons or links with no accessible name: {}", nameless.join(", ")));
    }
    let faults: Vec<String> = a.eval(ICON_FAULTS).await?;
    if !faults.is_empty() {
        return Err(format!("{path}: icon-only buttons with no aria-label or with a native title: {}", faults.join(", ")));
    }
    Ok(a.count(".icon-btn, .icon-tip").await)
}

/// The names of every page.
async fn names(a: &Admin) -> Result<usize, String> {
    let mut icons = 0;
    for path in PAGES.iter().chain(MORE.iter()) {
        open_still(a, path).await?;
        icons += check_page(a, path).await?;
    }
    Ok(icons)
}

const PREVIEW: &str = "[data-testid=row-preview]";

/// Desktop: the preview button names its row; hover shows a tooltip, Escape removes it; Tab to a header button shows one too.
async fn desktop(a: &Admin) -> Result<(), String> {
    open_still(a, "/admin/content/articles").await?;
    a.hover(PREVIEW).await?;
    let t = tip_checked(a, PREVIEW).await?;
    if !t["text"].as_str().is_some_and(|s| s.starts_with("Preview ") && s.len() > "Preview ".len()) {
        return Err(format!("the preview button does not name its row: {t}"));
    }
    shot(a, "icon-tip-light-1440").await?;
    a.press("Escape").await?;
    a.wait_until("Escape to remove the tooltip", "!document.querySelector('[data-testid=tooltip]')").await?;
    a.mouse_away().await?;
    a.set_media(true, false).await?;
    a.hover(PREVIEW).await?;
    tip_checked(a, PREVIEW).await?;
    shot(a, "icon-tip-dark-1440").await?;
    a.set_media(false, false).await?;
    a.mouse_away().await?;
    a.frames(10).await?;
    a.tab_to("theme-menu", 40).await?;
    tip_checked(a, "[data-testid=theme-menu]").await?;
    shot(a, "icon-tip-focus-light-1440").await?;
    // Issue #1025: a pointer that passes over the tooltip of the focused button and leaves does not close it.
    a.hover("[data-testid=tooltip]").await?;
    a.mouse_away().await?;
    a.frames(30).await?;
    if a.count("[data-testid=tooltip]").await == 0 {
        return Err("the tooltip of a focused button went away when the pointer passed over it and left".into());
    }
    a.press("Tab").await?;
    a.wait_until("the tooltip to go when the focus leaves", "!document.querySelector('[data-testid=tooltip]')").await
}

/// Phone: Tab shows the tooltip of the menu button, a pointer over a button shows none.
async fn phone(a: &Admin) -> Result<(), String> {
    a.resize(390, 844).await?;
    open_still(a, "/admin/content/articles").await?;
    a.tab_to("toggle-nav", 10).await?;
    tip_checked(a, "[data-testid=toggle-nav]").await?;
    shot(a, "icon-tip-focus-light-390").await?;
    a.press("Escape").await?;
    a.wait_until("Escape to remove the tooltip", "!document.querySelector('[data-testid=tooltip]')").await?;
    a.hover("[data-testid=theme-menu]").await?;
    a.frames(30).await?;
    if a.count("[data-testid=tooltip]").await > 0 {
        return Err("a pointer on a phone shows a tooltip".into());
    }
    Ok(())
}

async fn run(a: &Admin) -> Result<String, String> {
    let icons = names(a).await?;
    desktop(a).await?;
    phone(a).await?;
    Ok(format!(
        "{} pages: every button and link has an accessible name ({icons} icon-only buttons, each with an aria-label and no native title); hover and Tab show a tooltip with the label (whole, inside the window, off its button), the preview button names its row, Escape and leaving remove it, a pointer passing over the tooltip of a focused button does not, and at 390 px only the keyboard shows one",
        PAGES.len() + MORE.len()
    ))
}
