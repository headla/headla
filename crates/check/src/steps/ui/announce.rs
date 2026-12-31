//! The page frame for assistive technology: every page has a title, the first Tab reaches a skip
//! link, and a save is announced through the live regions (WCAG 2.2 SC 2.4.2 Page Titled, SC 2.4.1
//! Bypass Blocks and SC 4.1.3 Status Messages; issues #86, #85 and #84).

use super::a11y::SETTLED;
use crate::driver::Admin;
use crate::report::Report;
use crate::target::Target;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[
    crate::steps::StepInfo::new("titles", 280),
    crate::steps::StepInfo::new("skip-link", 290),
    crate::steps::StepInfo::new("live-region", 300),
];

/// The pages whose title is checked: path and the name the title starts with.
const TITLED: [(&str, &str); 8] = [
    ("/admin/content/authors", "Authors"),
    ("/admin/content/articles", "Articles"),
    ("/admin/users", "Users"),
    ("/admin/roles", "Roles & permissions"),
    ("/admin/activity", "Activity"),
    ("/admin/settings", "Project settings"),
    ("/admin/account", "Your account"),
    ("/admin/model/articles", "Articles data model"),
];

/// Wait until the document title is `want`.
async fn title_is(a: &Admin, want: &str) -> Result<(), String> {
    let waited = a
        .wait_until(
            &format!("the title \"{want}\""),
            &format!("document.title === {want:?}"),
        )
        .await;
    match waited {
        Ok(()) => Ok(()),
        Err(e) => {
            let seen: String = a
                .eval("location.pathname + ' has the title \"' + document.title + '\"'")
                .await
                .unwrap_or_default();
            Err(format!("{e}; {seen}"))
        }
    }
}

/// Every page says what it is, in the form `Page - Project - Headla`, and the title changes when
/// the person moves to another page without a reload. The pages before signing in have one too.
async fn titles(a: &Admin, base: &str) -> Result<String, String> {
    a.goto("/admin/").await?;
    a.wait("[data-testid=app-header]").await?;
    let project: String = a.text("[data-testid=project-name]").await?;
    let project = project.trim().to_string();
    if project.is_empty() {
        return Err("the header does not name the project".into());
    }
    for (path, page) in TITLED {
        a.goto(path).await?;
        a.wait("[data-testid=app-header]").await?;
        a.wait_until("the page to settle", SETTLED).await?;
        title_is(a, &format!("{page} - {project} - Headla")).await?;
    }
    // Moving inside the admin changes the title without loading the page again.
    a.eval::<bool>("(window.__loaded = true)").await?;
    crate::steps::ui::hub::go(a, "nav-users").await?;
    title_is(a, &format!("Users - {project} - Headla")).await?;
    crate::steps::ui::hub::go(a, "nav-activity").await?;
    title_is(a, &format!("Activity - {project} - Headla")).await?;
    if !a.eval::<bool>("window.__loaded === true").await? {
        return Err("the page was loaded again, the title was not changed in place".into());
    }
    // The pages before signing in, in a browser that is signed out.
    let out = Admin::open(base).await?;
    let before = async {
        out.goto("/admin/").await?;
        out.wait("[data-testid=login-card]").await?;
        title_is(&out, &format!("Sign in - {project} - Headla")).await?;
        out.goto("/admin/forgot-password").await?;
        title_is(&out, &format!("Forgot your password - {project} - Headla")).await
    }
    .await;
    out.close().await;
    before?;
    Ok(format!(
        "{} signed-in pages and the sign-in and forgot-password pages are titled \"Page - {project} - Headla\", and the title changes when you move between pages",
        TITLED.len()
    ))
}

/// The first Tab on a page reaches the skip link, which is drawn only while focused; Enter moves
/// the focus to the main content, past the header and the navigation, and keeps the address.
async fn skip_link(a: &Admin) -> Result<String, String> {
    a.goto("/admin/users").await?;
    a.wait_until("the page to settle", SETTLED).await?;
    let first: String = a
        .eval(
            "(() => { const f = [...document.querySelectorAll('a[href],button,input,select,textarea,[tabindex]')] \
             .filter(e => e.tabIndex >= 0 && !e.disabled)[0]; return f ? f.getAttribute('data-testid') || f.tagName : 'none'; })()",
        )
        .await?;
    if first != "skip-link" {
        return Err(format!(
            "the first focusable element is {first}, not the skip link"
        ));
    }
    let hidden: bool = a
        .eval(
            "document.querySelector('[data-testid=skip-link]').getBoundingClientRect().bottom <= 0",
        )
        .await?;
    if !hidden {
        return Err("the skip link is drawn before it has the focus".into());
    }
    a.press("Tab").await?;
    let focused: bool = a
        .eval(
            "(() => { const e = document.activeElement; const r = e.getBoundingClientRect(); \
             return e.getAttribute('data-testid') === 'skip-link' && r.top >= 0 && r.left >= 0 && r.bottom <= innerHeight \
             && getComputedStyle(e).outlineStyle !== 'none'; })()",
        )
        .await?;
    if !focused {
        return Err("the first Tab does not show the skip link with a focus ring".into());
    }
    a.press("Enter").await?;
    a.wait_until(
        "the focus to move to the main content",
        "document.activeElement === document.querySelector('main#content')",
    )
    .await?;
    if a.path().await != "/admin/users" {
        return Err("the skip link changed the address".into());
    }
    past_the_header(a).await?;
    Ok("first Tab reaches \"Skip to content\" (hidden until focused, with a focus ring), Enter focuses main#content without changing the address, and the next Tab is past the header and the navigation".into())
}

/// The next Tab after the skip link lands in the content, not in the header or the navigation.
async fn past_the_header(a: &Admin) -> Result<(), String> {
    a.press("Tab").await?;
    let past: bool = a
        .eval(
            "(() => { const e = document.activeElement; return !e.closest('[data-testid=app-header]') && !e.closest('[data-testid=app-navbar]') && e.getAttribute('data-testid') !== 'skip-link'; })()",
        )
        .await?;
    if !past {
        return Err("the next Tab after the skip link is still in the header or navigation".into());
    }
    Ok(())
}

/// A save is said in the polite region only; a refused one in the assertive region only.
async fn saved_then_refused(a: &Admin) -> Result<(), String> {
    // A change, so that there is something to save: the shortest password, 15 to 16.
    a.set_value("[data-testid=password-length-input]", "16")
        .await?;
    a.click("[data-testid=project-save]").await?;
    a.wait_until(
        "\"Settings saved\" in the polite region",
        "document.querySelector('[data-testid=live-polite]').innerText.includes('Settings saved')",
    )
    .await?;
    let quiet: bool = a
        .eval("document.querySelector('[data-testid=live-assertive]').innerText.trim() === ''")
        .await?;
    if !quiet {
        return Err("a save was announced in the assertive region".into());
    }
    a.wait_until(
        "the saved message to go",
        "document.querySelector('[data-testid=live-polite]').innerText.trim() === ''",
    )
    .await?;
    a.set_value("[data-testid=password-length-input]", "5")
        .await?;
    a.click("[data-testid=project-save]").await?;
    a.wait_until(
        "the error in the assertive region",
        "document.querySelector('[data-testid=live-assertive]').innerText.includes('between 15 and 128')",
    )
    .await?;
    let polite: bool = a
        .eval("!document.querySelector('[data-testid=live-polite]').innerText.includes('between 15 and 128')")
        .await?;
    if !polite {
        return Err("an error was announced in the polite region".into());
    }
    Ok(())
}

/// The live regions exist before anything is said; a save is announced politely, an error
/// assertively and only there.
async fn live_region(a: &Admin) -> Result<String, String> {
    a.goto("/admin/settings").await?;
    a.wait("[data-testid=project-card]").await?;
    a.wait_until(
        "the settings to load",
        "!!document.querySelector('[data-testid=password-length-input]')?.value",
    )
    .await?;
    let regions: bool = a
        .eval(
            "(() => { const p = document.querySelector('[data-testid=live-polite]'); const e = document.querySelector('[data-testid=live-assertive]'); \
             return !!p && !!e && p.getAttribute('role') === 'status' && p.getAttribute('aria-live') === 'polite' \
             && e.getAttribute('role') === 'alert' && e.getAttribute('aria-live') === 'assertive' \
             && document.querySelectorAll('[aria-live=assertive],[role=alert]').length === 1; })()",
        )
        .await?;
    if !regions {
        return Err(
            "the polite status region and the one assertive alert region are not in the page"
                .into(),
        );
    }
    saved_then_refused(a).await?;
    // Put the setting back and leave nothing on screen for the steps that follow.
    a.goto("/admin/settings").await?;
    a.wait_until(
        "the saved length",
        "document.querySelector('[data-testid=password-length-input]')?.value === '16'",
    )
    .await?;
    a.set_value("[data-testid=password-length-input]", "15")
        .await?;
    a.click("[data-testid=project-save]").await?;
    a.wait_toast("Settings saved").await?;
    a.wait_until(
        "the messages to go",
        "document.querySelectorAll('[data-testid^=toast]').length === 0",
    )
    .await?;
    Ok("both live regions are in the page before any message; \"Settings saved\" is said in role=status (polite) and a refused password rule in role=alert (assertive) only".into())
}

/// The three steps, on the main browser: title, skip link, live region.
pub(crate) async fn announce(a: &Admin, base: &str, t: &Target, r: &mut Report) {
    let done = titles(a, base).await;
    record(a, r, "titles", done).await;
    let done = skip_link(a).await;
    record(a, r, "skip-link", done).await;
    // The shortest password it saves is put back however it ends (issue #463).
    let done = crate::steps::settings::kept::kept(t, live_region(a)).await;
    record(a, r, "live-region", done).await;
}

/// Record a step; a failure also says where the page was.
async fn record(a: &Admin, r: &mut Report, step: &str, done: Result<String, String>) {
    match done {
        Ok(d) => r.record(step, true, d),
        Err(e) => {
            let at: String = a
                .eval(
                    "location.pathname + ' | title \"' + document.title + '\" | focus ' + (document.activeElement?.getAttribute('data-testid') || document.activeElement?.tagName) \
                     + ' | assertive \"' + (document.querySelector('[data-testid=live-assertive]')?.innerText || '-') + '\" | polite \"' + (document.querySelector('[data-testid=live-polite]')?.innerText || '-') + '\"'",
                )
                .await
                .unwrap_or_default();
            r.record(step, false, format!("{e} ({at})"));
        }
    }
}
