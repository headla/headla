//! The size of the text and the font of each person (issue #269): chosen on the account page, shown at once without a reload, saved with
//! the account, in force from the first paint after a reload and in another browser, the bundled font loads from the admin itself, and at
//! the largest size every screen passes the phone check at 390 px (no sideways scroll, nothing cut off, targets of 44 px, axe-core).
//! The closest step is `themes` (`theme.rs`): it checks the same path for the theme; this one is a file of its own because that file is
//! at the size limit and the size of the text is measured by the root size, not by a colour.

use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::json;

crate::steps::auto_step!("reading", 397, |c, r| {
    let Some(a) = c.admin else {
        return r.record("reading", false, "needs the browser");
    };
    let token = match c.target.admin_token().await {
        Ok(t) => t,
        Err(e) => return r.record("reading", false, e),
    };
    let done = run(a, c.base, c.target, &token).await;
    // However the step ends, the account reads the default size and font again.
    save(c.target, &token, "default", "default").await;
    let _ = a.goto("/admin/account").await;
    let _ = a.wait_until("the default size again", "document.documentElement.getAttribute('data-text-size') === 'default'").await;
    match done {
        Ok(d) => r.record("reading", true, d),
        Err(e) => r.record("reading", false, format!("{e} (at {})", a.path().await)),
    }
});

/// Save the size and the font of the account through the API.
async fn save(t: &Target, token: &str, size: &str, font: &str) {
    let body = json!({ "text_size": size, "font": font });
    t.call(Request::new("PATCH", "/users/me/preferences").token(Some(token)).json(body)).await;
}

/// Wait until the account holds `size` and `font`.
async fn account_has(t: &Target, token: &str, size: &str, font: &str) -> Result<(), String> {
    let mut got = super::theme::saved(t, token).await;
    for _ in 0..20 {
        if got["text_size"] == size && got["font"] == font {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        got = super::theme::saved(t, token).await;
    }
    Err(format!("the account holds {} and {}, not {size} and {font}", got["text_size"], got["font"]))
}

/// The root size in pixels and the size of the body text, as the browser computes them.
async fn sizes(a: &Admin) -> Result<(f64, f64), String> {
    let root: f64 = a.eval("parseFloat(getComputedStyle(document.documentElement).fontSize)").await?;
    let body: f64 = a.eval("parseFloat(getComputedStyle(document.body).fontSize)").await?;
    Ok((root, body))
}

/// Larger from the account page: the whole page grows at once without a reload, and the account has it.
async fn larger(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/account").await?;
    a.wait("[data-testid=reading-section]").await?;
    let (root, body) = sizes(a).await?;
    if (root, body) != (16.0, 15.0) {
        return Err(format!("the default size is a root of {root} px and text of {body} px, not 16 and 15"));
    }
    a.eval::<bool>("(window.__kept = 1, true)").await?;
    a.click("[data-testid=text-size-choice-larger]").await?;
    a.wait_until("the page at the larger size", "document.documentElement.getAttribute('data-text-size') === 'larger'").await?;
    let (root, body) = sizes(a).await?;
    let kept: bool = a.eval("window.__kept === 1").await?;
    if (root - 20.8).abs() > 0.01 || (body - 19.5).abs() > 0.01 || !kept {
        return Err(format!("larger: root {root} px (20.8), text {body} px (19.5), no reload {kept}"));
    }
    account_has(t, token, "larger", "default").await?;
    a.eval::<bool>("(document.querySelector('[data-testid=reading-section]').scrollIntoView({ block: 'center' }), true)").await?;
    crate::steps::items::form_changes::shot(a, "reading-larger-1440").await?;
    Ok("Larger grew the root to 20.8 px and the text to 19.5 px at once without a reload, and the account holds it".into())
}

/// The bundled font: chosen, drawn, loaded from the admin's own address, and nothing fetched from another host.
async fn font(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.click("[data-testid=font-choice-atkinson]").await?;
    a.wait_until("the page in the legible font", "document.documentElement.getAttribute('data-font') === 'atkinson'").await?;
    let family: String = a.eval("getComputedStyle(document.body).fontFamily").await?;
    if !family.starts_with("\"Atkinson Hyperlegible\"") {
        return Err(format!("the body font is {family}"));
    }
    a.wait_until("the font to load", "document.fonts.check('16px \"Atkinson Hyperlegible\"') && [...document.fonts].some((f) => f.family.includes('Atkinson') && f.status === 'loaded')").await?;
    let failed: String = a.eval("[...document.fonts].filter((f) => f.status === 'error').map((f) => f.family).join(',')").await?;
    let outside: String = a
        .eval("performance.getEntriesByType('resource').map((e) => new URL(e.name).origin).filter((o) => o !== location.origin).join(',')")
        .await?;
    if !failed.is_empty() || !outside.is_empty() {
        return Err(format!("a font face failed ({failed}) or something came from outside ({outside})"));
    }
    account_has(t, token, "larger", "atkinson").await?;
    Ok("the legible font is drawn and loaded from the admin itself, nothing from another host".into())
}

/// After a reload the size and the font are on the page at the first paint (before the admin has drawn anything).
async fn first_paint(a: &Admin) -> Result<String, String> {
    a.page
        .evaluate_on_new_document("document.addEventListener('readystatechange', () => { if (document.readyState === 'interactive' && !window.__first) window.__first = [document.documentElement.getAttribute('data-text-size'), document.documentElement.getAttribute('data-font'), !!document.querySelector('[data-testid=app-header]')].join('|'); });")
        .await
        .map_err(|e| e.to_string())?;
    a.goto("/admin/account").await?;
    a.wait("[data-testid=reading-section]").await?;
    let first: String = a.eval("window.__first || ''").await?;
    if first != "larger|atkinson|false" {
        return Err(format!("at the first paint the page had `{first}`, not larger|atkinson with no admin drawn yet"));
    }
    Ok("after a reload the size and the font are on the page before the admin draws".into())
}

/// Another browser signing in as the same person gets the same size and font.
async fn other_browser(base: &str) -> Result<String, String> {
    let b = Admin::open(base).await?;
    let signed = b.sign_in("admin@example.com", crate::password::demo()).await;
    let seen = match signed {
        Ok(()) => b.wait_until("the size in the other browser", SAME).await,
        Err(e) => Err(e),
    };
    b.close().await;
    seen.map(|()| "a second browser signing in as the same person showed the larger size and the legible font".to_string())
}

const SAME: &str = "document.documentElement.getAttribute('data-text-size') === 'larger' && document.documentElement.getAttribute('data-font') === 'atkinson'";

/// At 390 px and the largest size every screen passes the phone check.
async fn phone(base: &str) -> Result<String, String> {
    let (width, height) = crate::steps::ui::phone::PHONE;
    let a = Admin::open_sized(base, width, height, false).await?;
    let result = async {
        a.goto("/admin/").await?;
        a.sign_in("admin@example.com", crate::password::demo()).await?;
        a.wait_until("the larger size on the phone", "document.documentElement.getAttribute('data-text-size') === 'larger'").await?;
        crate::steps::ui::a11y::open_still(&a, "/admin/account").await?;
        a.eval::<bool>("(document.querySelector('[data-testid=reading-section]').scrollIntoView({ block: 'center' }), true)").await?;
        crate::steps::items::form_changes::shot(&a, "reading-larger-390").await?;
        let found = crate::steps::ui::phone::phone_at_size(&a, base, "larger").await;
        if found.is_empty() {
            Ok("every screen, the menu and the panels at 390 px and the largest size, and the pages before signing in: no sideways scroll, nothing cut off, targets of 44 px, axe-core finds 0 violations".to_string())
        } else {
            Err(format!("{} problems at 390 px and Larger: {}", found.len(), found.join(" | ")))
        }
    }
    .await;
    a.close().await;
    result
}

async fn run(a: &Admin, base: &str, t: &Target, token: &str) -> Result<String, String> {
    let grown = larger(a, t, token).await?;
    let legible = font(a, t, token).await?;
    let paint = first_paint(a).await?;
    let other = other_browser(base).await?;
    let narrow = phone(base).await?;
    let header = super::reading_header::all_inside(a).await?;
    let address = super::reading_header_address::whole(a).await?;
    Ok(format!("{grown}; {legible}; {paint}; {other}; {narrow}; {header}; {address}"))
}
