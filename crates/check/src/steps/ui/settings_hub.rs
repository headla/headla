//! The Settings hub (issues #313 and #343): the sidebar holds the content, the pages of daily work (Users, Activity) and, for people who may use any
//! page that sets the project up, one entry, Settings, at the bottom; those pages are in a list at the side of the hub, in groups.
//!
//! * **author**: an author sees the content and no Settings entry, no management page and no note about the API;
//! * **admin**: Users (own icon) and Activity are under Manage in the sidebar, Settings last; it opens the hub, a heading per group (issue #360);
//! * **a manager of users**: a role that may manage users and nothing in Settings sees Users in the sidebar and no Settings entry;
//! * **old addresses**: every address of a setup page opens as it did, with the hub around it and its own entry marked; Users and Activity open
//!   at their addresses with their sidebar entry marked, the normal page header and no hub;
//! * **keyboard and phone**: Tab and Enter walk the list, and on a phone the entry is in the menu, the list is a row of 44 px targets with the
//!   setup pages only, and the chip of the page that is open is in view.

use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::{json, Value};

// The step this file defines: it carries its own `run` and its own browsers, so no list names it (issue #295).
crate::steps::auto_step!("settings-hub", 92, |c, r| {
    let began = std::time::Instant::now();
    let limit = std::time::Duration::from_secs(180);
    match tokio::time::timeout(limit, run(c.base, c.target)).await {
        Ok(Ok(d)) => r.record_timed("settings-hub", true, d, began.elapsed()),
        Ok(Err(e)) => r.record_timed("settings-hub", false, e, began.elapsed()),
        Err(_) => r.record_timed("settings-hub", false, "did not finish in 180 s", began.elapsed()),
    }
});

/// The address of each page of the hub, the test id of its entry and the number of crumb links it has (issue #436): a list page has none
/// (the hub shows where it is), a page of one role or one collection leads back to its list.
const OLD_ADDRESSES: [(&str, &str, usize); 10] = [
    ("/admin/settings", "nav-settings", 0),
    ("/admin/roles", "nav-roles", 0),
    ("/admin/roles/018f0000-0000-7000-8000-00000000000e", "nav-roles", 1),
    ("/admin/model", "nav-model", 0),
    ("/admin/model/articles", "nav-model", 1),
    ("/admin/tokens", "nav-tokens", 0),
    ("/admin/sign-in-providers", "nav-providers", 0),
    ("/admin/webhooks", "nav-webhooks", 0),
    ("/admin/jobs", "nav-jobs", 0),
    // Server status has its own entry in the System group (issue #342).
    ("/admin/server", "nav-server", 0),
];

/// The addresses of the pages of daily work, with the test id of their sidebar entry (issue #343) and their number of crumb links.
const DAILY_ADDRESSES: [(&str, &str, usize); 3] = [
    ("/admin/users", "nav-users", 0),
    ("/admin/users/new", "nav-users", 1),
    ("/admin/activity", "nav-activity", 0),
];

/// What the hub lists: its heading, then the entries in order as `id=label` and a group heading as `#label` (issue #342: System apart).
const LISTED: &str = "[document.querySelector('[data-testid=hub-title]')?.textContent.trim() ?? '', ...[...document.querySelectorAll('.hub-nav > a[data-testid], .hub-nav > h3')].map(a => a.tagName === 'H3' ? '#' + a.textContent.trim() : a.dataset.testid.replace('nav-', '') + '=' + a.textContent.trim())].join(' | ')";

/// The sidebar's Settings, the hub's Project settings and Site settings have three different icons (issue #360).
const DISTINCT_ICONS: &str = "(() => { const svg = a => a?.querySelector('svg')?.innerHTML ?? ''; const v = [svg(document.querySelector('.navbar [data-testid=nav-hub]')), svg(document.querySelector('[data-testid=hub-nav] [data-testid=nav-settings]')), svg(document.querySelector('.navbar [data-testid=nav-site_settings]'))]; return v.every(x => x !== '') && new Set(v).size === 3; })()";

/// How many headings and buttons that close a part of the list the hub has besides its heading and the one of System (none).
const SUBHEADS: &str = "document.querySelectorAll('.hub-side h2:not([data-testid=hub-title]), .hub-side h3:not([data-testid=hub-group]), .hub-nav [aria-expanded]').length";

/// Users has an icon of its own: the shapes of its icon are not those of any other entry of the sidebar (Authors has the people icon), and a
/// line above the Manage heading (not between it and its pages) sets Users and Activity apart; the hub's heading is a name, not small capitals.
const OWN_ICON: &str = "(() => { const svg = a => a?.querySelector('svg')?.innerHTML ?? ''; const u = svg(document.querySelector('.navbar [data-testid=nav-users]')); \
    const others = [...document.querySelectorAll('.navbar a.nav-link:not([data-testid=nav-users])')].map(svg); \
    const w = q => parseFloat(getComputedStyle(document.querySelector(q)).borderTopWidth) || 0, t = document.querySelector('[data-testid=hub-title]'); \
    return u !== '' && !others.includes(u) && w('[data-testid=nav-group-main]') >= 1 && w('[data-testid=nav-daily]') === 0 && (!t || getComputedStyle(t).textTransform !== 'uppercase'); })()";

/// Management as the sidebar shows it: the test ids of the management pages found in the sidebar.
const SIDEBAR_MANAGEMENT: &str = "['nav-model', 'nav-users', 'nav-roles', 'nav-tokens', 'nav-webhooks', 'nav-jobs', 'nav-activity', 'nav-settings'].filter(t => !!document.querySelector('.navbar [data-testid=' + t + ']')).length";

/// The links of the sidebar after Content, in order (issue #343: Users, Activity, then Settings last).
const SIDEBAR_AFTER_CONTENT: &str = "[...document.querySelectorAll('.navbar > a.nav-link, .navbar [data-testid=nav-daily] > a.nav-link')].map(a => a.dataset.testid).join(' ') + (document.querySelector('.navbar > a.nav-link:last-child[data-testid=nav-hub]') ? ' last' : '')";

async fn sign_in(base: &str, email: &str, size: (u32, u32)) -> Result<Admin, String> {
    let a = Admin::open_sized(base, size.0, size.1, false).await?;
    a.goto("/admin/").await?;
    a.sign_in(email, crate::password::demo()).await?;
    a.wait("[data-testid=app-navbar]").await?;
    a.wait("[data-testid=nav-articles]").await?;
    Ok(a)
}

/// An author sees the content and nothing of management.
async fn author(base: &str) -> Result<String, String> {
    let a = sign_in(base, "author@example.com", (1440, 900)).await?;
    a.settled().await?;
    let hub = a.count("[data-testid=nav-hub]").await;
    let managing: usize = a.eval(SIDEBAR_MANAGEMENT).await?;
    let sidebar = a.text("[data-testid=app-navbar]").await?;
    a.close().await;
    if hub != 0 || managing != 0 || sidebar.contains("REST API") {
        return Err(format!(
            "an author's sidebar has {hub} Settings entries, {managing} management pages and says {sidebar:?}"
        ));
    }
    Ok("an author sees the content and no Settings entry, no management page and no note about the API".into())
}

/// Users and Activity are entries of the sidebar; the Settings entry is the last and opens the hub, with the groups, their pages and headings
/// that close and open them.
async fn groups(a: &Admin) -> Result<String, String> {
    let sidebar: String = a.eval(SIDEBAR_AFTER_CONTENT).await?;
    if sidebar != "nav-users nav-activity nav-hub last" {
        return Err(format!("after Content the sidebar has {sidebar:?}"));
    }
    a.click("[data-testid=nav-hub]").await?;
    a.wait("[data-testid=hub-nav]").await?;
    let listed: String = a.eval(LISTED).await?;
    let want = "Settings | #Data and access | model=Data model | roles=Roles & permissions | policies=Policies | #Developers | tokens=API tokens | webhooks=Webhooks | #Project | settings=Project settings | providers=Sign-in providers | #System | jobs=Background jobs | server=Server status";
    let note: bool = a.eval("document.body.innerText.includes('REST API at') || !!document.querySelector('[data-testid=hub-api-note]')").await?;
    let (subheads, own): (usize, bool) = (a.eval(SUBHEADS).await?, a.eval(OWN_ICON).await?);
    let apart: bool = a.eval(DISTINCT_ICONS).await?;
    if listed != want || note || subheads != 0 || !own || !apart {
        return Err(format!(
            "the hub lists {listed:?}; it has a note about the API: {note}; {subheads} more headings; Users has its own icon and a line before it: {own}; the sidebar's Settings, the hub's Project settings and Site settings have three different icons: {apart}"
        ));
    }
    Ok("Users and Activity are entries of the sidebar, apart from the collections by a line, Users with an icon of its own, and Settings is the last; it opens the hub: a heading over each group (Data and access, Developers, Project, System), and no note about the API; Settings, Project settings and Site settings each have an icon of their own".into())
}

/// How far the heading of the hub is below the first heading of the sidebar, in pixels (0 when the hub is not beside the page).
const LEVEL: &str = "((h, s) => h && s && getComputedStyle(document.querySelector('.hub-nav')).flexDirection === 'column' ? h.getBoundingClientRect().top - s.getBoundingClientRect().top : 0)(document.querySelector('[data-testid=hub-title]'), document.querySelector('.navbar .nav-group-head'))";

/// Every address of a management page opens as before, with the hub around it and its own entry marked.
async fn old_addresses(a: &Admin) -> Result<String, String> {
    for (path, entry, crumbs) in OLD_ADDRESSES {
        a.goto(path).await?;
        a.wait("[data-testid=hub-nav]").await?;
        a.wait(&format!("[data-testid={entry}][aria-current=page]")).await.map_err(|e| format!("{path}: {e}"))?;
        a.wait("main h1").await.map_err(|e| format!("{path}: {e}"))?;
        let at = a.path().await;
        if at != path {
            return Err(format!("{path} opened {at}"));
        }
        // The first heading of the hub is on the line of the first heading of the sidebar, on every page (issue #341).
        let gap: f64 = a.eval(LEVEL).await?;
        if gap.abs() > 1.0 {
            return Err(format!("{path}: the first heading of the hub is {gap:.1}px below the first heading of the sidebar"));
        }
        // Issues #354 and #436: no crumb leads to Project settings or the hub from a page not under it, and each page has its own crumb count.
        crate::steps::ui::settings_hub_crumbs::check(a, path, crumbs).await?;
        // Issue #360: the tile of the page shows the icon of its entry in the hub.
        let tile: bool = a.eval(&format!("((t, e) => !t || (!!e && e.innerHTML === t.innerHTML))(document.querySelector('main [data-testid=page-tile] svg'), document.querySelector('[data-testid=hub-nav] [data-testid={entry}] svg'))")).await?;
        if !tile {
            return Err(format!("{path}: the tile does not show the icon of the page's entry in the hub"));
        }
    }
    for (path, entry, crumbs) in DAILY_ADDRESSES {
        a.goto(path).await?;
        a.wait(&format!(".navbar [data-testid={entry}].active")).await.map_err(|e| format!("{path}: {e}"))?;
        a.wait("main .page-head h1").await.map_err(|e| format!("{path}: {e}"))?;
        crate::steps::ui::settings_hub_crumbs::check(a, path, crumbs).await?;
        let hub = a.count("[data-testid=hub-nav]").await;
        if hub != 0 || a.count("[data-testid=nav-hub].active").await != 0 {
            return Err(format!("{path} is drawn in the Settings hub ({hub} lists)"));
        }
    }
    Ok(format!("the {} old addresses of setup pages open as they did, with the hub around them, their own entry marked and its first heading level with the sidebar's, no crumb leads to Project settings or the hub from a page not under it and each page has its own number of crumbs, and each page's tile has its entry's icon; the {} of Users and Activity open with their sidebar entry marked, the normal page header, no hub and no crumb into the hub", OLD_ADDRESSES.len(), DAILY_ADDRESSES.len()))
}

/// Tab goes from one entry to the next and Enter opens it.
async fn keyboard(a: &Admin) -> Result<String, String> {
    a.goto("/admin/tokens").await?;
    a.wait("[data-testid=hub-nav]").await?;
    a.eval::<bool>("(document.querySelector('#hub-link-nav-tokens').focus(), true)").await?;
    a.press("Tab").await?;
    let next: String = a.eval("document.activeElement?.dataset?.testid || ''").await?;
    if next != "nav-webhooks" {
        return Err(format!("Tab from API tokens went to {next:?}"));
    }
    a.press("Enter").await?;
    a.wait_until("the page of Webhooks", "location.pathname === '/admin/webhooks'").await?;
    a.wait("[data-testid=nav-webhooks][aria-current=page]").await?;
    Ok("Tab goes from API tokens to Webhooks in the hub and Enter opens it".into())
}

/// The select of the hub on a phone: its height, its left and right edges, the top of the heading against it, the page it names and the
/// pages it offers once opened (issue #342: a select in place of a row that scrolled and cut the words at both edges).
const PICK: &str = "(() => { const p = document.querySelector('[data-testid=hub-pick]'); const r = p.getBoundingClientRect(); const t = document.querySelector('[data-testid=hub-title]').getBoundingClientRect(); \
    const row = document.querySelector('.hub-nav'); return { height: r.height, left: r.left, right: r.right, inside: r.left >= 0 && r.right <= innerWidth, \
    row_hidden: !row.offsetParent, beside: Math.abs((t.top + t.height / 2) - (r.top + r.height / 2)) <= 2 && t.right <= r.left, \
    names: p.textContent.trim(), wide: document.documentElement.scrollWidth - innerWidth }; })()";

/// The pages the open select offers, by value and label, and its group headings as `#label` (issue #342).
const OFFERED: &str = "[...document.querySelectorAll('.popover [role=option], .popover .lb-group')].map(o => o.classList.contains('lb-group') ? '#' + o.textContent.trim() : o.dataset.value.replace('nav-', '') + '=' + o.textContent.trim()).join(' | ')";

#[derive(serde::Deserialize)]
struct Pick {
    height: f64,
    inside: bool,
    row_hidden: bool,
    beside: bool,
    names: String,
    wide: f64,
}

/// On a phone the Settings entry is in the menu; the heading Settings and a select of the hub pages are one row above the page; the
/// select is a 44 px target that names the open page whole, offers its eight pages and opens the one picked; the page does not widen.
async fn phone(base: &str) -> Result<String, String> {
    let a = sign_in(base, "admin@example.com", (390, 844)).await?;
    // Issue #1587: the entries of the menu are in the page also while it is shut (hidden, not removed). A shut phone menu is moved off
    // the screen (`translateX(-100%)`), so a click on Settings right after one press of the button goes to a point left of the window
    // and hits nothing, and the select never came (60 s). The route effect of the shell (`use_route_effects`) shuts the menu on every
    // route change, and the redirect after sign-in (Home to the first collection) is one: a menu opened just before is shut again.
    // The menu is opened as a person does (`open_menu`: its scrim is drawn only while it is open; if it does not stay, the button is
    // pressed once more), and the entry is clicked only then. The note says why a second press was needed.
    let menu = a.open_menu("[data-testid=toggle-nav]", "[data-testid=nav-scrim]").await?;
    a.click("[data-testid=nav-hub]").await?;
    a.wait("[data-testid=hub-pick]").await?;
    let p: Pick = a.eval(PICK).await?;
    a.click("[data-testid=hub-pick]").await?;
    a.wait(".popover [role=option]").await?;
    let offered: String = a.eval(OFFERED).await?;
    a.press("Escape").await?;
    let want = "#Data and access | model=Data model | roles=Roles & permissions | policies=Policies | #Developers | tokens=API tokens | webhooks=Webhooks | #Project | settings=Project settings | providers=Sign-in providers | #System | jobs=Background jobs | server=Server status";
    let mut wrong = vec![];
    for (entry, path, name) in [("nav-settings", "/admin/settings", "Project settings"), ("nav-jobs", "/admin/jobs", "Background jobs")] {
        crate::steps::ui::hub::go(&a, entry).await?;
        a.wait_until(path, &format!("location.pathname === '{path}'")).await?;
        let shown: String = a.eval("document.querySelector('[data-testid=hub-pick]').textContent.trim()").await?;
        if shown != name {
            wrong.push(format!("{path} named {shown:?}"));
        }
    }
    a.close().await;
    if p.height < 43.5 || !p.inside || !p.row_hidden || !p.beside || p.wide > 1.0 || offered != want || !wrong.is_empty() {
        return Err(format!(
            "on a phone the select of the hub is {:.0}px high, inside the window: {}, the row of links hidden: {}, the heading beside it: {}, it names {:?}, offers {offered:?}, the page is {:.0}px too wide; {wrong:?}",
            p.height, p.inside, p.row_hidden, p.beside, p.names, p.wide
        ));
    }
    Ok(format!("on a phone the heading Settings and a {:.0} px select are one row above the page; the select names the open page whole ({}), offers the five setup pages and, under System, Background jobs and Server status, and opens the one picked; the page does not scroll sideways{}", p.height, p.names, crate::driver::noted(&[menu])))
}

/// A role that may manage users and nothing in Settings: its people see Users in the sidebar and no Settings entry (issue #343). The role and
/// the person are made through the API and removed again.
async fn users_only(base: &str, t: &Target) -> Result<String, String> {
    let admin = t.admin_token().await?;
    let call = |method: &'static str, path: &str, body: Option<Value>| {
        let r = Request::new(method, path).token(Some(&admin));
        t.call(match body { Some(b) => r.body(b), None => r })
    };
    let role = call("POST", "/roles", Some(json!({"name": "User managers", "description": "issue 343"}))).await;
    let role_id = role.data()["id"].as_str().unwrap_or_default().to_string();
    let grant = json!({"role": role_id, "collection": "headla:users", "privilege": "select", "effect": "allow"});
    let granted = call("POST", "/permissions", Some(grant)).await.status;
    let email = "user-manager@example.com";
    let made = crate::steps::auth::accounts::make_user(t, &admin, email, &[&role_id]).await;
    let seen = match &made {
        Ok(_) if granted < 300 => sidebar_of(base, email).await,
        Ok(_) => Err(format!("the grant on users was answered {granted}")),
        Err(e) => Err(e.clone()),
    };
    if let Ok(id) = &made {
        call("DELETE", &format!("/users/{id}"), None).await;
    }
    call("DELETE", &format!("/roles/{role_id}"), None).await;
    match seen? {
        (1, 0, 0) => Ok("a person who may manage users and nothing in Settings sees Users in the sidebar and no Settings entry".into()),
        (users, activity, hub) => Err(format!("a manager of users has {users} Users, {activity} Activity and {hub} Settings entries")),
    }
}

/// (Users, Activity, Settings) entries of the sidebar `email` sees.
async fn sidebar_of(base: &str, email: &str) -> Result<(usize, usize, usize), String> {
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    a.goto("/admin/").await?;
    a.sign_in(email, crate::steps::auth::accounts::PASSWORD).await?;
    let ready = a.wait(".navbar [data-testid=nav-users]").await;
    let _ = a.settled().await;
    let seen = (
        a.count(".navbar [data-testid=nav-users]").await,
        a.count(".navbar [data-testid=nav-activity]").await,
        a.count("[data-testid=nav-hub]").await,
    );
    a.close().await;
    ready.map(|_| seen)
}

async fn run(base: &str, t: &Target) -> Result<String, String> {
    let one = author(base).await?;
    let admin = sign_in(base, "admin@example.com", (1440, 900)).await?;
    let result = async {
        let two = groups(&admin).await?;
        let three = old_addresses(&admin).await?;
        let four = keyboard(&admin).await?;
        Ok::<_, String>(format!("{two}; {three}; {four}"))
    }
    .await;
    admin.close().await;
    let five = phone(base).await?;
    let six = users_only(base, t).await?;
    Ok(format!("{one}; {}; {five}; {six}", result?))
}
