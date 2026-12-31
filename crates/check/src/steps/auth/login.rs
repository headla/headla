//! The sign-in page: form panel beside a full-height picture, wrong password
//! shows an inline error, the password can be shown, then a real sign-in.

use crate::driver::Admin;
use crate::report::Report;
use super::login_panel::{marks_fault, names_the_version, Panel};

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("login", 20)];

const LAYOUT: &str = "(() => { const f = document.querySelector('[data-testid=login-form-panel]').getBoundingClientRect(); \
    const p = document.querySelector('[data-testid=login-picture-panel]').getBoundingClientRect(); \
    const art = document.querySelector('[data-testid=login-art]'); \
    const logo = document.querySelector('[data-testid=login-art-logo]'); \
    const l = logo.getBoundingClientRect(); \
    return [Math.round(f.left), Math.round(f.width / innerWidth * 100), Math.round(p.left), Math.round(p.height), innerHeight, \
      getComputedStyle(art).backgroundImage.includes('gradient') ? 'navy' : 'plain', \
      getComputedStyle(logo).backgroundImage.includes('headla-mark-colour-on-dark.svg') ? 'mark' : 'no-mark', Math.round(l.width), \
      document.querySelectorAll('[data-testid=login-picture]').length].join('|'); })()";
/// Everything that could draw a mark in the panel (issue #32), as a `Panel`.
const MARKS: &str = "(() => { const q = s => document.querySelector(s), cs = getComputedStyle; \
    const panel = q('[data-testid=login-picture-panel]'), art = q('[data-testid=login-art]'), logo = q('[data-testid=login-art-logo]'); \
    const all = [panel, art, logo]; \
    return JSON.stringify({ layers: cs(art).backgroundImage, children: art.children.length, text: art.textContent.trim().length, \
      pseudo: all.flatMap(e => [cs(e, '::before').content, cs(e, '::after').content]), \
      logo_children: logo.children.length, logo_layers: cs(logo).backgroundImage, \
      shadows: all.map(e => cs(e).boxShadow), borders: all.map(e => cs(e).borderWidth), \
      dark: matchMedia('(prefers-color-scheme: dark)').matches }); })()";
/// The panel's mark file loads.
const MARK_LOADS: &str = "fetch('/admin/brand/headla-mark-colour-on-dark.svg').then(r => r.ok && (r.headers.get('content-type') || '').includes('svg'))";
const PICTURE: &str = "!!document.querySelector('[data-testid=login-art-logo]')";

/// Form on the left (35–48 % wide), the navy space panel on the right, full height, with the mark (no photo, no teal).
/// Returns (ok, raw layout, form width %).
async fn split_layout(a: &Admin) -> Result<(bool, String, i64), String> {
    a.wait_until("the sign-in picture", PICTURE).await?;
    let layout: String = a.eval(LAYOUT).await?;
    let parts: Vec<&str> = layout.split('|').collect();
    let num = |i: usize| crate::driver::parts::number_at(&parts, i, -1);
    let ok = num(0) == 0
        && (35..=48).contains(&num(1))
        && num(2) > 0
        && num(3) >= num(4)
        && parts.get(5) == Some(&"navy")
        && parts.get(6) == Some(&"mark")
        && num(7) >= 100
        && num(8) == 0
        && a.eval::<bool>(MARK_LOADS).await.unwrap_or(false);
    Ok((ok, layout.clone(), num(1)))
}

/// The panel in one theme: the layout holds and nothing but the stars, the navy and the logo is drawn (issue #32).
async fn panel_in(a: &Admin, dark: bool) -> Result<i64, String> {
    a.set_media(dark, false).await?;
    let theme = if dark { "dark" } else { "light" };
    let (ok, layout, width) = split_layout(a).await?;
    let raw: String = a.eval(MARKS).await?;
    let panel: Panel = serde_json::from_str(&raw).map_err(|e| format!("the panel probe: {e}"))?;
    if !ok {
        return Err(format!("layout {layout} in the {theme} theme"));
    }
    if panel.dark != dark {
        return Err(format!("the page is not in the {theme} theme"));
    }
    match marks_fault(&panel) {
        Some(fault) => Err(format!("the sign-in panel in the {theme} theme draws {fault}")),
        None => Ok(width),
    }
}

/// Half the loop of the logo's glow (7 s in `auth.css`): two pictures this far apart are as different as the glow makes them.
const HALF_A_GLOW: std::time::Duration = std::time::Duration::from_millis(3500);

/// Two pictures of the sign-in page taken half a glow apart are equal (issue #174): a page that moves on its own is pictured
/// the same on every run, so `--compare` of two runs of one build finds no difference. The wait is the point of the test.
/// The email field has the focus, as after a sign-in that failed, so its text cursor, which blinks, is in both pictures' way.
async fn pictured_the_same(a: &Admin) -> Result<(), String> {
    a.eval::<bool>("(document.querySelector('[data-testid=login-email]').focus(), true)").await?;
    let first = a.picture().await?;
    tokio::time::sleep(HALF_A_GLOW).await;
    let second = a.picture().await?;
    match crate::compare::same_png(&first, &second)? {
        None => Ok(()),
        Some(what) => {
            // Both pictures are kept for the one who reads the report, and the focused element is named.
            let dir = std::path::Path::new("shots/review-174");
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(dir.join("login-first.png"), &first);
            let _ = std::fs::write(dir.join("login-second.png"), &second);
            let focus: String = a.eval("document.activeElement ? document.activeElement.tagName + ' ' + (document.activeElement.dataset.testid || '') : ''").await.unwrap_or_default();
            Err(format!("two pictures of the sign-in page differ: {what} (focus on {focus})"))
        }
    }
}

/// Wrong password: inline error; then the show/hide toggle. Returns (error, shown, hidden).
async fn wrong_password_and_toggle(a: &Admin) -> Result<(String, String, String), String> {
    a.type_into("[data-testid=login-email]", "admin@example.com")
        .await?;
    a.type_into("[data-testid=login-password]", "wrong-password")
        .await?;
    a.click("[data-testid=login-submit]").await?;
    a.wait("[data-testid=login-error]").await?;
    let error = a.text("[data-testid=login-error]").await?;
    let kind = "document.querySelector('[data-testid=login-password]').type";
    a.click("[data-testid=login-password-toggle]").await?;
    let shown: String = a.eval(kind).await?;
    a.click("[data-testid=login-password-toggle]").await?;
    let hidden: String = a.eval(kind).await?;
    Ok((error, shown, hidden))
}

async fn checked(a: &Admin) -> Result<String, String> {
    a.wait("[data-testid=login-card]").await?;
    // A step waits for the very text it expects, read the way it is compared: the card can be on screen before its labels
    // are drawn (issue #790), and a label can change after it first shows, from a key to its translation (issue #882).
    let title = a.text_when(".auth-title", |t| t == "Welcome back").await?;
    let keep = a
        .text_when("[data-testid=remember-me]", |t| t == "Keep me signed in")
        .await?;
    if names_the_version(&a.text("body").await?) {
        return Err("the sign-in page names the version to someone signed out".into());
    }
    let dark = panel_in(a, true).await;
    let light = panel_in(a, false).await;
    let width = dark.and(light)?;
    // Its verdict comes after the sign-in, so a difference still leaves the browser signed in for the steps after this one.
    let pictured = pictured_the_same(a).await;
    let (error, shown, hidden) = wrong_password_and_toggle(a).await?;
    if shown != "text" || hidden != "password" || error.is_empty() {
        return Err(format!(
            "title \"{title}\", checkbox \"{keep}\", toggle {shown}/{hidden}, error \"{error}\""
        ));
    }
    a.set_value("[data-testid=login-password]", crate::password::demo())
        .await?;
    a.click("[data-testid=login-submit]").await?;
    a.wait("[data-testid=app-header]").await?;
    pictured?;
    Ok(format!(
        "split screen: form panel on the left ({width}% wide), full-height navy space panel with the Headla mark on the right and only its 10 stars and 2 navy layers in the light and the dark theme, two pictures of the page 3.5 s apart equal, \"{title}\", wrong password showed \"{error}\" inline, password toggle switched text/password, \"{keep}\", no version named; then signed in"
    ))
}

pub(crate) async fn sign_in_page(a: &Admin, r: &mut Report) -> Result<(), String> {
    match checked(a).await {
        Ok(d) => {
            r.record("login", true, d);
            Ok(())
        }
        Err(e) => {
            r.record("login", false, e.clone());
            // Still try to get in so the other steps can run.
            a.set_value("[data-testid=login-password]", crate::password::demo())
                .await
                .ok();
            a.click("[data-testid=login-submit]").await.ok();
            a.wait("[data-testid=app-header]").await.map_err(|_| e)
        }
    }
}
