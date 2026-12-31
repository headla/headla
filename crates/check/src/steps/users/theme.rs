//! The look of the admin for each person (issue #124): the choice is made from the user menu and applies at once, follows the person
//! to another browser, "system" follows the operating system as it changes, the first paint has the right theme, and a person
//! builds a custom theme with a live preview that cannot be saved while a colour pair fails contrast. Axe-core runs on the
//! account page, with the editor open, in the light, the dark and the custom theme.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::{json, Value};

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("themes", 395)];

const DARK_PAGE: &str = "#030409";
const LIGHT_PAGE: &str = "#f4f6fa";

/// The value of a custom property on the root element, as the browser computes it.
fn var(name: &str) -> String {
    format!("getComputedStyle(document.documentElement).getPropertyValue('{name}').trim()")
}

async fn page_is(a: &Admin, colour: &str, what: &str) -> Result<(), String> {
    a.wait_until(what, &format!("{} === '{colour}'", var("--page")))
        .await
}

const CHOICE_SHOWN: &str = "document.documentElement.getAttribute('data-theme-choice') ?? ''";

/// Choose from the menu in the header. The choice is on the page before the account has answered (issue #418), so the theme editor
/// starts from it. The click reaches the admin through its async runtime: the step waits for the choice (one read was flaky).
async fn pick(a: &Admin, choice: &str) -> Result<(), String> {
    a.click("[data-testid=theme-menu]").await?;
    a.wait("[data-testid=theme-menu-list]").await?;
    a.click(&format!("[data-testid=theme-{choice}]")).await?;
    let shown = format!("{CHOICE_SHOWN} === '{choice}'");
    a.wait_until(&format!("the page to show {choice} after it was chosen"), &shown)
        .await
}

pub(super) async fn saved(t: &Target, token: &str) -> Value {
    let me = Request::new("GET", "/users/me/preferences").token(Some(token));
    t.call(me).await.data().clone()
}

/// Dark from the menu: the page changes at once without a reload, `color-scheme` follows, and the account has it.
async fn switch(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/account").await?;
    a.wait("[data-testid=appearance-section]").await?;
    a.eval::<bool>("(window.__kept = 1, true)").await?;
    pick(a, "dark").await?;
    page_is(a, DARK_PAGE, "the dark theme").await?;
    let scheme: String = a
        .eval("getComputedStyle(document.documentElement).colorScheme")
        .await?;
    let kept: bool = a.eval("window.__kept === 1").await?;
    let choice: String = a
        .eval("document.documentElement.getAttribute('data-theme-choice')")
        .await?;
    if scheme != "dark" || !kept || choice != "dark" {
        return Err(format!(
            "dark: color-scheme {scheme}, no reload {kept}, choice {choice}"
        ));
    }
    let mut stored = saved(t, token).await;
    for _ in 0..20 {
        if stored["theme"] == "dark" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        stored = saved(t, token).await;
    }
    if stored["theme"] != "dark" {
        return Err(format!("the account holds {stored}"));
    }
    pick(a, "light").await?;
    page_is(a, LIGHT_PAGE, "the light theme").await?;
    pick(a, "dark").await?;
    page_is(a, DARK_PAGE, "the dark theme again").await?;
    Ok("Dark from the user menu changed the page at once without a reload (color-scheme dark) and the account holds it".into())
}

/// Another browser signing in as the same person gets the same theme.
async fn other_browser(base: &str) -> Result<String, String> {
    let b = Admin::open(base).await?;
    let result = async {
        b.sign_in("admin@example.com", crate::password::demo())
            .await?;
        page_is(&b, DARK_PAGE, "the dark theme in the other browser").await?;
        Ok("a second browser signing in as the same person showed the dark theme".to_string())
    }
    .await;
    b.close().await;
    result
}

/// "System" follows the operating system, also when it changes while the page is open.
async fn system(a: &Admin) -> Result<String, String> {
    pick(a, "system").await?;
    a.set_media(true, false).await?;
    page_is(a, DARK_PAGE, "the page to follow a dark system").await?;
    a.set_media(false, false).await?;
    page_is(a, LIGHT_PAGE, "the page to follow a light system").await?;
    Ok(
        "\"Use system setting\" followed the system to dark and back while the page was open"
            .into(),
    )
}

/// After a reload the stylesheet is not the first to know: the head script has set the theme before the first paint.
async fn first_paint(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    pick(a, "dark").await?;
    page_is(a, DARK_PAGE, "the dark theme").await?;
    let order: bool = a
        .eval(
            "(() => { const s = document.head.querySelector('script[src=\"/admin/theme-init.js\"]'); \
             const l = document.head.querySelector('link[rel=stylesheet]'); \
             return !!s && !!l && !s.defer && !s.async && s.type !== 'module' \
             && !!(s.compareDocumentPosition(l) & Node.DOCUMENT_POSITION_FOLLOWING); })()",
        )
        .await?;
    if !order {
        return Err("theme-init.js is not a blocking script before the stylesheet".into());
    }
    a.eval::<bool>("(location.reload(), true)").await?;
    let mut seen = String::new();
    for _ in 0..400 {
        let probe = a.eval::<String>(
            "[document.readyState, document.documentElement.getAttribute('data-theme'), String(!!document.querySelector('.boot-loader'))].join(' ')",
        );
        if let Ok(now) = probe.await {
            if now.ends_with("true") && !now.starts_with("loading") {
                seen = now;
                break;
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    if !seen.is_empty() && !seen.contains(" dark ") {
        let copy: String = a.eval("localStorage.getItem('headla.theme') ?? 'none'").await?;
        let me = saved(t, token).await["theme"].clone();
        return Err(format!("the first paint had the wrong theme: {seen} (the browser kept {copy}, the account holds {me})"));
    }
    a.wait("[data-testid=app-header]").await?;
    page_is(a, DARK_PAGE, "the dark theme after the reload").await?;
    let note = if seen.is_empty() {
        "the page booted before it could be sampled"
    } else {
        "while the loader was still showing"
    };
    Ok(format!(
        "after a reload the head script set the theme before the stylesheet ({note})"
    ))
}

async fn type_colour(a: &Admin, name: &str, value: &str) -> Result<(), String> {
    a.set_value(&format!("[data-testid=colour-{name}-text]"), value)
        .await
}

/// The editor: a pair that fails is marked and cannot be saved, a typed value that is not a colour changes nothing, and a good
/// theme previews live, saves, and is there after a reload.
async fn custom(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    pick(a, "light").await?;
    a.click("[data-testid=theme-customise-button]").await?;
    a.wait("[data-testid=theme-editor]").await?;
    type_colour(a, "text", "#dddddd").await?;
    a.wait("[data-testid=theme-failing]").await?;
    let blocked: bool = a
        .eval("document.querySelector('[data-testid=theme-save]').disabled")
        .await?;
    let mark = a.text("[data-testid=colour-text-marks]").await?;
    if !blocked || !mark.contains(":1 and needs 4.5:1") {
        return Err(format!(
            "a failing pair: save disabled {blocked}, mark \"{mark}\""
        ));
    }
    let before = a.eval::<String>(&var("--primary")).await?;
    type_colour(a, "accent", "#fff;}body{display:none}").await?;
    a.wait_until(
        "the refusal to read it",
        "document.querySelector('[data-testid=colour-accent-text]').getAttribute('aria-invalid') === 'true'",
    )
    .await?;
    let after = a.eval::<String>(&var("--primary")).await?;
    let shown: String = a.eval("getComputedStyle(document.body).display").await?;
    if before != after || shown == "none" {
        return Err(format!(
            "a typed value reached the page: {before} -> {after}, body {shown}"
        ));
    }
    type_colour(a, "text", "#0b0f17").await?;
    type_colour(a, "accent", "#7b2cbf").await?;
    a.wait("[data-testid=theme-passes]").await?;
    a.wait_until(
        "the live preview",
        &format!("{} === '#7b2cbf'", var("--primary")),
    )
    .await?;
    a.click("[data-testid=theme-save]").await?;
    a.wait_toast("Theme saved").await?;
    let stored = saved(t, token).await;
    if stored["theme"] != "custom" || stored["custom_theme"]["colours"]["accent"] != "#7b2cbf" {
        return Err(format!("the account holds {stored}"));
    }
    a.reload().await?;
    a.wait("[data-testid=app-header]").await?;
    a.wait_until("my theme after a reload", &format!("{} === '#7b2cbf' && document.documentElement.getAttribute('data-theme-choice') === 'custom'", var("--primary"))).await?;
    Ok("a pair that failed was marked with its ratio and Save was off; a typed value that was not a colour changed nothing; a good theme previewed live, saved, and was there after a reload".into())
}

/// Reset and Cancel: the editor goes back to its base, and closing it brings the saved theme back.
async fn reset_and_cancel(a: &Admin) -> Result<String, String> {
    a.goto("/admin/account").await?;
    a.click("[data-testid=theme-customise-button]").await?;
    a.wait("[data-testid=theme-editor]").await?;
    type_colour(a, "accent", "#6d28d9").await?;
    a.wait_until(
        "the preview",
        &format!("{} === '#6d28d9'", var("--primary")),
    )
    .await?;
    a.click("[data-testid=theme-reset]").await?;
    a.wait_until(
        "the base accent",
        &format!("{} === '#1c4ca8'", var("--primary")),
    )
    .await?;
    a.click("[data-testid=theme-cancel]").await?;
    a.wait_until(
        "the saved theme",
        &format!("{} === '#7b2cbf'", var("--primary")),
    )
    .await?;
    Ok("Reset went back to the base colours and Cancel brought the saved theme back".into())
}

/// Axe on the account page with the editor open, in the light, the dark and the custom theme.
async fn axe(a: &Admin) -> Result<String, String> {
    a.goto("/admin/account").await?;
    a.click("[data-testid=theme-customise-button]").await?;
    a.wait("[data-testid=theme-editor]").await?;
    let mut found = vec![];
    for choice in ["light", "dark", "custom"] {
        pick(a, choice).await?;
        a.wait_until(
            "the choice",
            &format!("document.documentElement.getAttribute('data-theme-choice') === '{choice}'"),
        )
        .await?;
        a.settled().await?;
        for v in a.axe().await? {
            found.push(format!("{choice}: {}", v.describe()));
        }
    }
    if found.is_empty() {
        Ok("axe-core found 0 violations on the account page with the theme editor open, in the light, dark and custom theme".into())
    } else {
        Err(found.join(" | "))
    }
}

async fn restore(a: &Admin, t: &Target, token: &str) {
    let body = json!({"theme": "system", "custom_theme": null});
    let patch = Request::new("PATCH", "/users/me/preferences")
        .token(Some(token))
        .body(body);
    t.call(patch).await;
    let _ = a.set_media(false, false).await;
}

async fn run(a: &Admin, base: &str, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let result = async {
        let switched = switch(a, t, &token).await?;
        let other = other_browser(base).await?;
        let system = system(a).await?;
        let paint = first_paint(a, t, &token).await?;
        let made = custom(a, t, &token).await?;
        let reset = reset_and_cancel(a).await?;
        let axed = axe(a).await?;
        Ok(format!(
            "{switched}; {other}; {system}; {paint}; {made}; {reset}; {axed}"
        ))
    }
    .await;
    restore(a, t, &token).await;
    result
}

pub(crate) async fn themes(a: &Admin, base: &str, t: &Target, r: &mut Report) {
    match run(a, base, t).await {
        Ok(d) => r.record("themes", true, d),
        Err(e) => r.record("themes", false, format!("{e} (at {})", a.path().await)),
    }
}
