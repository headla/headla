//! Issue #44: a user is a full page at `/admin/users/{id}` with tabs; direct
//! links and back/forward work, and the page edits, creates and removes users.

use crate::driver::Admin;
use crate::report::Report;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("user", 120)];

/// The id of the row of the user with this email (on the Users page).
fn row_id(email: &str) -> String {
    format!(
        "([...document.querySelectorAll('[data-testid=user-row]')].find(r => r.innerText.includes({email:?})) || {{ dataset: {{}} }}).dataset.id || ''"
    )
}

/// Click a row: the person's page (issue #252), with no panel in the way.
async fn open_from_list(a: &Admin, email: &str) -> Result<String, String> {
    crate::steps::ui::hub::go(a, "nav-users").await?;
    a.wait_until(
        "the users",
        "document.querySelectorAll('[data-testid=user-row]').length >= 3",
    )
    .await?;
    let id: String = a.eval(&row_id(email)).await?;
    a.click(&format!("[data-testid=user-row][data-id=\"{id}\"]"))
        .await?;
    a.wait_until(
        "the user page",
        &format!("location.pathname === '/admin/users/{id}'"),
    )
    .await?;
    a.wait_until(
        "the profile",
        &format!("document.querySelector('[data-testid=user-email]')?.value === {email:?}"),
    )
    .await?;
    Ok(id)
}

/// The right panel of a detail page, open: a click on a row opens the page with the panel closed (issue #252), so the button of the page opens it.
/// The panel can close after it was read as open (the admin draws the page again and reads its saved layout a second time), so the step waits
/// until the panel is open and clicks again when it finds it closed.
async fn open_panel(a: &Admin, content: &str) -> Result<(), String> {
    // A real boolean: while the admin draws the boot screen the shell is missing, and that counts as "not open yet".
    const OPEN: &str = "!!document.querySelector('[data-testid=app-shell]')?.classList.contains('aside-open')";
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(45) {
        // The page has to be drawn before its panel can be asked about: a panel that was left open is still open after a reload.
        a.wait("[data-testid=toggle-aside]").await?;
        if !a.eval::<bool>(OPEN).await.unwrap_or(false) {
            a.click("[data-testid=toggle-aside]").await?;
            // The click opens the panel a moment later: look for five seconds before a click is repeated, or the second one would close it.
            for _ in 0..50 {
                if a.eval::<bool>(OPEN).await.unwrap_or(false) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        }
        if a.eval::<bool>(&format!("{OPEN} && !!document.querySelector({content:?})")).await.unwrap_or(false) {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err(format!("the panel did not stay open with \"{content}\""))
}

/// The right panel on a detail page is about this record, never a list hint;
/// a page with nothing to show has no button for it.
async fn panel_context(a: &Admin) -> Result<(), String> {
    let text = |sel: &str| format!("(document.querySelector({sel:?})?.innerText || '')");
    open_panel(a, "[data-testid=aside-user]").await?;
    // The panel opens with its heading and a loader and fills in when the person has been read: wait for the facts, then read them.
    a.wait_until(
        "the facts of the panel",
        "(document.querySelector('[data-testid=aside-user]')?.innerText || '').includes('Last sign-in')",
    )
    .await?;
    let panel: String = a.eval(&text("[data-testid=app-aside]")).await?;
    for want in [
        "editor@example.com",
        "Status",
        "Roles",
        "Created",
        "Last sign-in",
    ] {
        if !panel.contains(want) {
            return Err(format!("the user panel does not say \"{want}\": {panel}"));
        }
    }
    let created: String = a
        .eval("(() => { const dt = [...document.querySelectorAll('[data-testid=aside-user] dt')].find(d => d.innerText === 'Created'); return dt ? dt.nextElementSibling.innerText : ''; })()")
        .await?;
    if panel.contains("Click a ")
        || a.count("[data-testid=aside-hint]").await != 0
        || created.is_empty()
    {
        return Err(format!(
            "the user panel shows a list hint or no Created line (\"{created}\"): {panel}"
        ));
    }
    a.goto("/admin/content/articles/1").await?;
    open_panel(a, "[data-testid=aside-item]").await?;
    a.wait_until(
        "the item in the panel",
        "(document.querySelector('[data-testid=aside-item]')?.innerText || '').includes('ID')",
    )
    .await?;
    let item: String = a.eval(&text("[data-testid=app-aside]")).await?;
    if !item.contains("ID")
        || item.contains("Click a ")
        || a.count("[data-testid=aside-hint]").await != 0
    {
        return Err(format!("the item panel is not about the item: {item}"));
    }
    a.goto("/admin/users/new").await?;
    a.wait("[data-testid=page-title]").await?;
    let closed: bool = a
        .eval("(() => { const a = document.querySelector('[data-testid=app-aside]'); return !document.querySelector('[data-testid=toggle-aside]') && (!a || a.hidden); })()")
        .await?;
    if !closed {
        return Err("a new user has a panel button or an open panel although it has nothing to show".into());
    }
    // The red star has its legend at the top of the form (issue #342).
    let note = a.text("[data-testid=user-tab-profile] [data-testid=required-note]").await?;
    if note != "* marks a required field" {
        return Err(format!("the new user form explains its star as \"{note}\", not \"* marks a required field\""));
    }
    page_facts(a).await
}

/// Settings and the page of a role have the panel button too (issue #341), and their panel says their own facts, never a list hint.
async fn page_facts(a: &Admin) -> Result<(), String> {
    for (page, want) in [("/admin/settings", "Server version"), ("/admin/roles/018f0000-0000-7000-8000-00000000000e", "Members")] {
        a.goto(page).await?;
        // The facts of the page's own panel (`aside-facts`, issue #351); a list's row panel is `aside-selection`.
        open_panel(a, "[data-testid=aside-facts]").await?;
        let panel: String = a.eval("document.querySelector('[data-testid=app-aside]').innerText").await?;
        if !panel.contains(want) || panel.contains("Click a ") {
            return Err(format!("the panel of {page} does not say \"{want}\" or shows a list hint: {panel}"));
        }
        close_panel_kept(a).await?;
    }
    Ok(())
}

/// Close the right panel and wait until the admin has kept the closed state: it saves the layout a moment after the click, and a page opened
/// before that reads the old, open state (issue #1914).
async fn close_panel_kept(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=toggle-aside]").await?;
    a.wait_until(
        "the closed panel to be kept",
        "(() => { const k = Object.keys(localStorage).filter(k => k.startsWith('headla.layout.')); \
         return k.length > 0 && k.every(n => JSON.parse(localStorage.getItem(n)).aside_open === false); })()",
    )
    .await
}

/// Tabs and breadcrumbs of the page (no back link beside them).
async fn furniture(a: &Admin) -> Result<(), String> {
    let tabs = a.count("[data-testid=tabs] [role=tab]").await;
    let back = a.count("[data-testid=back-link]").await;
    let crumbs = a
        .count("[data-testid=breadcrumbs] a[href='/admin/users']")
        .await;
    let modal = a.count("[data-testid=user-modal], .modal").await;
    // The breadcrumb is the one way back: no "Back to Users" beside it (issue #341).
    if tabs != 4 || back != 0 || crumbs != 1 || modal != 0 {
        return Err(format!("user page: {tabs} tabs, {back} back link(s), {crumbs} breadcrumb link(s), {modal} dialog(s)"));
    }
    a.click("[data-testid=tab-roles]").await?;
    a.wait("[data-testid=user-role-018f0000-0000-7000-8000-00000000000e]").await?;
    a.click("[data-testid=tab-sessions]").await?;
    a.wait("[data-testid=sessions-card]").await?;
    a.click("[data-testid=tab-profile]").await
}

/// Change the first name, save, refresh: it stays. The demo person then gets the old name back, which later steps look for.
async fn edit(a: &Admin, id: &str) -> Result<(), String> {
    for name in ["Erina", "Erin"] {
        a.set_value("[data-testid=user-first-name]", name).await?;
        a.click("[data-testid=user-save]").await?;
        a.wait_toast("User saved").await?;
        a.goto(&format!("/admin/users/{id}")).await?;
        a.wait_until(
            "the saved name after a refresh",
            &format!("document.querySelector('[data-testid=user-first-name]')?.value === '{name}'"),
        )
        .await?;
        a.settled().await?;
    }
    Ok(())
}

/// The breadcrumb back, then browser back and forward.
async fn history(a: &Admin, id: &str) -> Result<(), String> {
    a.click("[data-testid=breadcrumbs] a[href='/admin/users']").await?;
    a.wait_until("the list", "location.pathname === '/admin/users'")
        .await?;
    a.eval::<bool>("(history.back(), true)").await?;
    a.wait_until(
        "back to the user",
        &format!("location.pathname === '/admin/users/{id}'"),
    )
    .await?;
    a.eval::<bool>("(history.forward(), true)").await?;
    a.wait_until(
        "forward to the list",
        "location.pathname === '/admin/users'",
    )
    .await
}

/// A person's Activity tab lists what they changed.
async fn activity_tab(a: &Admin) -> Result<(), String> {
    let id = open_from_list(a, "admin@example.com").await?;
    super::activity_panel::make_updates(a).await?;
    a.goto(&format!("/admin/users/{id}")).await?;
    a.click("[data-testid=tab-activity]").await?;
    a.wait_until(
        "the user's changes",
        "document.querySelectorAll('[data-testid=user-activity-row]').length >= 1",
    )
    .await?;
    // Issue #512: a click on a row shows that row's event in the right panel, one row after the other.
    super::activity_panel::each_row_has_its_own_details(a).await?;
    super::activity_panel::pictures(a).await
}

/// A user made through the page has a creation time in the panel (the demo
/// users were made before the log started).
async fn created_shown(a: &Admin) -> Result<(), String> {
    open_panel(a, "[data-testid=aside-user]").await?;
    a.wait_until(
        "the new user's creation time",
        "(() => { const dt = [...document.querySelectorAll('[data-testid=aside-user] dt')].find(d => d.innerText === 'Created'); \
         const v = dt ? dt.nextElementSibling.innerText : ''; return v.length > 8 && v !== '—' && v.includes(String(new Date().getFullYear())); })()",
    )
    .await
}

/// Create a user on `/admin/users/new`, then remove them from their page; what the page menu needed to open (issue #556).
async fn create_and_remove(a: &Admin) -> Result<String, String> {
    crate::steps::ui::hub::go(a, "nav-users").await?;
    a.click("button[aria-label='New user']").await?;
    a.wait_until(
        "the new user form",
        "location.pathname === '/admin/users/new'",
    )
    .await?;
    // The form invites by email when email can be sent; this step types a password instead.
    a.click("[data-testid=user-invite]").await?;
    a.type_into("[data-testid=user-email]", "page-test@example.com")
        .await?;
    a.type_into("[data-testid=user-password]", "page-test-password-01")
        .await?;
    a.click("[data-testid=user-save]").await?;
    a.wait_until(
        "the new user's page",
        "/^\\/admin\\/users\\/(?!new$)[^/]+$/.test(location.pathname)",
    )
    .await?;
    created_shown(a).await?;
    // The person's page settles, the menu opens and stays open until the page is still, and its entry is clicked while it is shown
    // (issue #556).
    let menu = a
        .pick_from_menu("[data-testid=page-menu]", "[data-testid=page-menu-list] [data-testid=delete-user]")
        .await?;
    a.click("[data-testid=confirm-yes]").await?;
    a.wait_until("the list again", "location.pathname === '/admin/users'")
        .await?;
    a.wait_until(
        "three users again",
        "document.querySelectorAll('[data-testid=user-row]').length === 3",
    )
    .await?;
    Ok(menu)
}

pub(crate) async fn user_page(a: &Admin, r: &mut Report) {
    let checked: Result<String, String> = async {
        let id = open_from_list(a, "editor@example.com").await?;
        panel_context(a).await?;
        a.goto(&format!("/admin/users/{id}")).await?;
        a.wait("[data-testid=user-email]").await?;
        furniture(a).await?;
        edit(a, &id).await?;
        history(a, &id).await?;
        activity_tab(a).await?;
        create_and_remove(a).await
    }
    .await;
    match checked {
        Ok(menu) => r.record("user", true, format!("a row click shows the person in the panel and Open goes to /admin/users/{{id}} (no dialog): Profile, Roles, Sessions and Activity tabs and a breadcrumb (no second back link); the first name was edited and saved there and kept after a refresh; the right panel shows this person (email, status, roles, created, last sign-in) and, on an item, its details, with no panel button on a new user (settings and a role show their own facts in their panel); back, forward and the breadcrumb work; the Activity tab lists a person's changes; a user was created on /admin/users/new and removed from their page{}", if menu.is_empty() { String::new() } else { format!(" ({menu})") })),
        Err(e) => r.record("user", false, format!("{e} (at {})", a.path().await)),
    }
}
