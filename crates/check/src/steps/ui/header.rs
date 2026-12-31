//! Issue #41: every list page has the shared header, and its "+" create
//! button is found by its accessible name and has a tooltip.

use crate::driver::Admin;
use crate::report::Report;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("header", 100)];

/// (navbar link, accessible name of the create button, its test id). The roles page writes its action on the button ("+ New role", design
/// review of issue #106); the other pages draw a "+".
const PAGES: [(&str, &str, &str); 4] = [
    ("nav-articles", "New article", "new-item"),
    ("nav-users", "New user", "new-user"),
    ("nav-roles", "New role", "new-role"),
    ("nav-model", "New collection", "new-collection"),
];

/// Is the button in the shared header, a "+" with its name beside it (or the name alone as its accessible name), with a tooltip of its name?
fn inspect(name: &str, testid: &str) -> String {
    format!(
        "(() => {{ const b = document.querySelector(\"button[aria-label='{name}']\"); if (!b) return 'missing'; \
         const ok = [!!b.closest('.page-head'), !b.hasAttribute('title'), (b.innerText.trim() === '' || b.innerText.trim() === '{name}') && !!b.querySelector('svg'), \
         b.dataset.testid === '{testid}', b.getBoundingClientRect().right > innerWidth / 2, \
         (() => {{ const t = document.querySelector('[data-testid=toggle-aside]'); if (!t) return true; const p = b.getBoundingClientRect(), q = t.getBoundingClientRect(); \
           return Math.abs(p.height - q.height) <= 1 && Math.abs((p.top + p.bottom) / 2 - (q.top + q.bottom) / 2) <= 1; }})()]; \
         return ok.every(Boolean) ? 'ok' : ok.join('|'); }})()"
    )
}

async fn create_buttons(a: &Admin) -> Result<(), String> {
    for (nav, name, testid) in PAGES {
        crate::steps::ui::hub::go(a, nav).await?;
        a.wait(&format!("button[aria-label='{name}']")).await?;
        let seen: String = a.eval(&inspect(name, testid)).await?;
        if seen != "ok" {
            return Err(format!("\"{name}\" on {nav}: {seen} (in header, no native title (the tooltip layer shows the name), a plus and its name, test id, on the right, the panel button as high and centred on the same line)"));
        }
    }
    for nav in ["nav-activity", "nav-settings"] {
        crate::steps::ui::hub::go(a, nav).await?;
        a.wait("[data-testid=page-title]").await?;
        if a.count(".page-head").await != 1 {
            return Err(format!("{nav} has no shared page header"));
        }
    }
    Ok(())
}

/// The create button opens the form, and the collection page keeps its
/// secondary actions in the header menu.
async fn actions(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=nav-articles]").await?;
    a.click("button[aria-label='New article']").await?;
    a.wait_until(
        "the new item page",
        "location.pathname === '/admin/content/articles/new'",
    )
    .await?;
    a.goto("/admin/model/articles").await?;
    a.click("[data-testid=page-menu]").await?;
    a.wait_until(
        "the header menu",
        "(document.querySelector('[data-testid=page-menu-list]')?.innerText || '').includes('Open items') \
         && (document.querySelector('[data-testid=page-menu-list]')?.innerText || '').includes('Delete collection')",
    )
    .await?;
    a.eval::<bool>("(document.querySelector('.popover-scrim')?.click(), true)")
        .await?;
    a.wait_until(
        "the menu to close",
        "!document.querySelector('[data-testid=page-menu-list]')",
    )
    .await
}

/// The bar at the top (issue #342): the theme menu and Sign out are outlined buttons of one height, centred on one line, and the
/// account link is marked as the current page on the account page only.
/// The sidebar button at the start of the bar is outlined and as high as the others too (issue #342: a bare icon among outlined buttons).
const APP_HEADER: &str = "(() => { const q = s => document.querySelector(`[data-testid=app-header] [data-testid=${s}]`); \
    const t = q('theme-menu'), o = q('sign-out'), l = q('account-link'), n = q('toggle-nav'); if (!t || !o || !l || !n) return 'missing'; \
    const outlined = e => { const c = getComputedStyle(e); return parseFloat(c.borderTopWidth) >= 1 && c.borderTopColor !== 'rgba(0, 0, 0, 0)'; }; \
    const r = t.getBoundingClientRect(), u = o.getBoundingClientRect(), v = n.getBoundingClientRect(); \
    return [outlined(t) && outlined(n), outlined(o), Math.abs(r.height - u.height) <= 1 && Math.abs(v.height - u.height) <= 1, Math.abs((r.top + r.bottom) / 2 - (u.top + u.bottom) / 2) <= 1, \
      l.getAttribute('aria-current') || 'none'].join('|'); })()";

async fn app_header(a: &Admin) -> Result<(), String> {
    for (path, current) in [("/admin/account", "page"), ("/admin/users", "false")] {
        a.goto(path).await?;
        a.wait("[data-testid=page-title]").await?;
        let seen: String = a.eval(APP_HEADER).await?;
        let want = format!("true|true|true|true|{current}");
        if seen != want {
            return Err(format!("the header on {path}: {seen}, not {want} (theme, sidebar button and Sign out outlined, as high, centred; the account link current)"));
        }
    }
    Ok(())
}

pub(crate) async fn create_button(a: &Admin, r: &mut Report) {
    let checked: Result<(), String> = async {
        create_buttons(a).await?;
        app_header(a).await?;
        super::review_342::desktop(a).await?;
        super::review_342::phone(a).await?;
        actions(a).await
    }
    .await;
    match checked {
        Ok(()) => r.record("header", true, "items, users, roles and data model pages share one header: a \"+\" icon button found by its accessible name (New article, New user, New role, New collection) with its name written beside the \"+\" and a tooltip, on the right, activity and settings use the same header, a collection's secondary actions sit in its header menu, and the bar at the top has an outlined theme button and Sign out of one height and marks the account link as current on the account page only; the measured faults of the second review of issue #342 stay fixed".to_string()),
        Err(e) => r.record("header", false, format!("{e} (at {})", a.path().await)),
    }
}
