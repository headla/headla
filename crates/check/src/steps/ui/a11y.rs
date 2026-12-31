//! Accessibility of every page, light and dark (issue #101; WCAG 2.2 level AA): axe-core runs the
//! WCAG 2.0, 2.1 and 2.2 A and AA rules (contrast 1.4.3 and 1.4.11, names and roles 4.1.2, target
//! size 2.5.8 and more) on each page and on the menus and dialogs opened from them, and a keyboard
//! pass tabs through a list page and checks that every stop shows where the focus is (SC 2.4.7)
//! and is not covered (SC 2.4.11). Zero violations is the bar; a page that fails names the rule and
//! the place.

use super::axe_pages::{in_time, look_at, stopped, PAGE_LIMIT};
use crate::driver::Admin;
use crate::report::Report;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[
    crate::steps::StepInfo::new("axe-light", 240),
    crate::steps::StepInfo::new("axe-dark", 250),
    crate::steps::StepInfo::new("keyboard", 260),
];

/// The signed-in pages every sweep opens, and what to wait for on each.
pub(crate) const PAGES: [&str; 18] = [
    "/admin/content/articles",
    "/admin/content/articles/1",
    "/admin/content/authors",
    "/admin/content/site_settings",
    "/admin/activity",
    "/admin/users",
    "/admin/users/new",
    "/admin/roles",
    "/admin/roles/018f0000-0000-7000-8000-00000000000e",
    "/admin/model",
    "/admin/model/articles",
    "/admin/tokens",
    "/admin/jobs",
    "/admin/settings",
    "/admin/server",
    "/admin/account",
    "/admin/content/articles/new",
    "/admin/components",
];

/// Nothing is still loading: no spinner, no skeleton rows.
pub(crate) const SETTLED: &str = "!!document.querySelector('main') && !document.querySelector('.loader:not([data-demo=true])') && !document.querySelector('[data-testid=table-loading]')";

/// Open a screen and wait until it has drawn and is still.
pub(crate) async fn open_still(a: &Admin, path: &str) -> Result<(), String> {
    a.goto(path).await?;
    a.wait("[data-testid=app-header]").await?;
    a.wait_until("the page to settle", SETTLED).await?;
    a.settled().await
}

/// Open the "Create API token" dialog from the keyboard (Enter on its button) and wait until the focus is in it (`inside`).
pub(crate) async fn token_dialog(a: &Admin, inside: &str) -> Result<(), String> {
    a.eval::<bool>("(document.querySelector('[data-testid=new-token]').focus(), true)")
        .await?;
    a.press("Enter").await?;
    a.wait("[data-testid=token-modal]").await?;
    a.wait_until("the focus to move into the dialog", inside)
        .await
}

/// Open a page and run axe on it. Findings are named by page.
async fn sweep(a: &Admin, path: &str, found: &mut Vec<String>) -> Result<(), String> {
    look_at(found, path, async {
        open_still(a, path).await?;
        a.axe().await
    })
    .await
}

/// The menus and dialogs of a page, opened and checked.
async fn opened(a: &Admin, found: &mut Vec<String>) -> Result<(), String> {
    let steps: [(&str, &str, &str, &str); 4] = [
        (
            "/admin/content/articles",
            "[data-testid=columns-menu]",
            "[data-testid=columns-popover]",
            "the Columns panel",
        ),
        (
            "/admin/model/articles",
            "[data-testid=page-menu]",
            "[data-testid=page-menu-list]",
            "the page menu",
        ),
        (
            "/admin/tokens",
            "[data-testid=new-token]",
            "[data-testid=token-modal]",
            "the new token dialog",
        ),
        (
            "/admin/model/articles",
            "[data-testid=new-field]",
            "[data-testid=field-modal]",
            "the add field dialog",
        ),
    ];
    for (path, open, shown, name) in steps {
        let look = async {
            a.goto(path).await?;
            a.wait_until("the page to settle", SETTLED).await?;
            a.click(open).await?;
            a.wait(shown).await?;
            a.settled().await?;
            a.axe().await
        };
        look_at(found, &format!("{path} with {name} open"), look).await?;
    }
    Ok(())
}

/// The pages before signing in, each with what is on it once its form is drawn. The class `auth-split` does not say that: the empty page
/// that waits for the appearance has it too (issue #1165; the step `appearance` holds these selectors to that page).
pub(crate) const SIGNED_OUT: [(&str, &str); 2] = [
    ("/admin/", "[data-testid=login-card]"),
    ("/admin/forgot-password", "[data-testid=forgot-page]"),
];

/// Open a page of [`SIGNED_OUT`] and wait until its form is drawn and still.
pub(crate) async fn open_signed_out(a: &Admin, (path, form): (&str, &str)) -> Result<(), String> {
    a.goto(path).await?;
    a.wait(form).await?;
    a.settled().await
}

/// The pages before signing in, measured with axe.
async fn signed_out(a: &Admin, found: &mut Vec<String>) -> Result<(), String> {
    for page in SIGNED_OUT {
        let look = async {
            open_signed_out(a, page).await?;
            a.axe().await
        };
        look_at(found, &format!("{} (signed out)", page.0), look).await?;
    }
    Ok(())
}

/// Every page, menu and dialog, one after another, each within its own time.
async fn sweep_pages(a: &Admin, found: &mut Vec<String>) -> Result<(), String> {
    signed_out(a, found).await?;
    in_time("signing in", PAGE_LIMIT, async {
        a.goto("/admin/").await?;
        a.sign_in("admin@example.com", crate::password::demo())
            .await
    })
    .await?
    .map_err(|e| format!("could not sign in: {e}"))?;
    for path in PAGES {
        sweep(a, path, found).await?;
    }
    opened(a, found).await?;
    super::gallery::gallery_popovers(a, found).await
}

/// Every page in one colour scheme: the violations found (empty when there are none). A page that does not finish in its time ends it.
pub(crate) async fn sweep_all(base: &str, dark: bool) -> Result<(usize, Vec<String>), String> {
    let a = in_time(
        "opening the browser",
        PAGE_LIMIT,
        Admin::open_sized(base, 1440, 900, dark),
    )
    .await??;
    let mut found = vec![];
    let done = sweep_pages(&a, &mut found).await;
    a.close().await;
    done.map_err(|why| stopped(why, &found))?;
    Ok((PAGES.len() + 5 + super::gallery::GALLERY.len(), found))
}

/// What a person sees while tabbing: is the focus drawn, and is it not covered?
const FOCUS_STATE: &str = "(() => { const el = document.activeElement; if (!el || el === document.body) return 'body'; \
    const s = getComputedStyle(el); \
    const drawn = (s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0) || (s.boxShadow && s.boxShadow !== 'none'); \
    const r = el.getBoundingClientRect(); \
    const top = document.elementFromPoint(Math.min(Math.max(r.x + r.width / 2, 0), innerWidth - 1), Math.min(Math.max(r.y + r.height / 2, 0), innerHeight - 1)); \
    const reachable = !!top && (el.contains(top) || top.contains(el)); \
    const name = (el.getAttribute('data-testid') || el.getAttribute('aria-label') || el.tagName + '.' + el.className).toString().slice(0, 40); \
    return [drawn ? 'drawn' : 'not-drawn', reachable ? 'visible' : 'covered', name].join('|'); })()";

/// Tab through a list page in both themes: every stop draws its focus and is not covered (issue #209: focus is
/// visible on every control in the light and the dark theme).
pub(crate) async fn keyboard(base: &str) -> Result<String, String> {
    let light = keyboard_in(base, false).await?;
    let dark = keyboard_in(base, true).await?;
    Ok(format!("light theme: {light}; dark theme: {dark}"))
}

/// Tab through a list page in one theme.
async fn keyboard_in(base: &str, dark: bool) -> Result<String, String> {
    let a = Admin::open_sized(base, 1440, 900, dark).await?;
    let result = async {
        a.goto("/admin/").await?;
        a.sign_in("admin@example.com", crate::password::demo())
            .await?;
        a.goto("/admin/content/articles").await?;
        a.wait_until("the list", SETTLED).await?;
        a.wait("[data-testid=item-row]").await?;
        a.eval::<bool>("(document.body.focus(), document.activeElement?.blur(), true)")
            .await?;
        let mut stops = 0;
        let mut bad = vec![];
        for _ in 0..45 {
            a.press("Tab").await?;
            let state: String = a.eval(FOCUS_STATE).await?;
            let parts: Vec<&str> = state.split('|').collect();
            if parts.first() == Some(&"body") {
                break;
            }
            stops += 1;
            if parts.first() != Some(&"drawn") || parts.get(1) != Some(&"visible") {
                bad.push(state);
            }
        }
        if stops < 10 || !bad.is_empty() {
            return Err(format!(
                "{stops} stops by Tab; focus not drawn or covered at: {}",
                bad.join(", ")
            ));
        }
        let modal = dialog(&a).await?;
        Ok(format!(
            "{stops} Tab stops on the articles list, every one draws its focus and is not covered; {modal}"
        ))
    }
    .await;
    a.close().await;
    result
}

/// Is the focus inside the open dialog?
const IN_DIALOG: &str = "!!document.activeElement?.closest('[data-testid=token-modal]')";

/// The dialog pattern (WAI-ARIA Authoring Practices, Dialog (Modal)): focus moves in when it
/// opens, Tab and Shift+Tab never leave it, Escape closes it and the focus is back on its button.
async fn dialog(a: &Admin) -> Result<String, String> {
    a.goto("/admin/tokens").await?;
    a.wait_until("the page", SETTLED).await?;
    token_dialog(a, IN_DIALOG).await?;
    for n in 0..14 {
        a.press("Tab").await?;
        if !a.eval::<bool>(IN_DIALOG).await? {
            return Err(format!("Tab number {} left the dialog", n + 1));
        }
    }
    a.press("Escape").await?;
    a.wait_until(
        "Escape to close the dialog",
        "!document.querySelector('[data-testid=token-modal]')",
    )
    .await?;
    a.wait_until(
        "the focus to return to the button that opened it",
        "document.activeElement === document.querySelector('[data-testid=new-token]')",
    )
    .await?;
    Ok(
        "the dialog takes the focus, 14 Tabs stay inside, Escape closes it and returns the focus"
            .into(),
    )
}

/// Record the sweep of one colour scheme.
pub(crate) fn record_sweep(
    r: &mut Report,
    step: &str,
    dark: bool,
    done: (Result<(usize, Vec<String>), String>, std::time::Duration),
) {
    let scheme = if dark { "dark" } else { "light" };
    let (result, took) = done;
    match result {
        Ok((pages, found)) if found.is_empty() => r.record_timed(
            step,
            true,
            format!("axe-core 4.14.1, WCAG 2.2 A and AA rules, {scheme}: {pages} pages, menus and dialogs with 0 violations"),
            took,
        ),
        Ok((_, found)) => r.record_timed(step, false, format!("{scheme}: {} violations: {}", found.len(), found.join(" | ")), took),
        Err(e) => r.record_timed(step, false, format!("{scheme}: {e}"), took),
    }
}
