//! Each role sees only the areas it can use (issue #544). The closest step is `author` of `ui/settings_hub.rs`, which checks that an
//! author's sidebar has no Settings entry; that file has 298 lines and this step needs its own browsers and pictures, so it is a file of
//! its own.
//!
//! * **editor** and **author**: the sidebar has the content and nothing of management (no Users, Activity or Settings); the address of
//!   every page only an administrator may use (the data model, roles, API tokens, webhooks, jobs, project settings, sign-in providers,
//!   server status, the people, a new person and the activity) shows the no-access screen at that address, naming the page, with no hub
//!   and no page button;
//! * **admin**: the Settings entry, Users and Activity are there and the hub lists every setup page, so the checks above cannot pass on an
//!   admin that hides everything.
//!
//! The measured look of the no-access screen is in `role_areas_look.rs`; with `HEADLA_CHECK_SHOTS` set, `role_areas_shots.rs` takes the
//! pictures of each role's navigation and of the no-access screen, light and dark, at 1440 and 390 px.

use crate::driver::Admin;

// The step this file defines: it opens its own browsers, so no list names it (issue #295).
crate::steps::auto_step!("role-areas", 94, |c, r| {
    let began = std::time::Instant::now();
    let limit = std::time::Duration::from_secs(300);
    match tokio::time::timeout(limit, run(c.base)).await {
        Ok(Ok(d)) => r.record_timed("role-areas", true, d, began.elapsed()),
        Ok(Err(e)) => r.record_timed("role-areas", false, e, began.elapsed()),
        Err(_) => r.record_timed("role-areas", false, "did not finish in 300 s", began.elapsed()),
    }
});

/// The addresses of the pages only an administrator may use, and the name each no-access screen gives the page: every page that needs a
/// privilege on a system resource, detail pages too. The admin's test `the_self_test_opens_every_page_only_an_administrator_may_use`
/// goes over the route registry and fails while a page of it is missing here.
pub(super) const CLOSED: [(&str, &str); 17] = [
    ("/admin/model", "Data model"),
    ("/admin/model/articles", "Articles data model"),
    ("/admin/roles", "Roles & permissions"),
    ("/admin/roles/editor", "Roles & permissions"),
    ("/admin/policies", "Policies"),
    ("/admin/policies/p1", "Policies"),
    ("/admin/tokens", "API tokens"),
    ("/admin/webhooks", "Webhooks"),
    ("/admin/webhooks/1", "Webhook"),
    ("/admin/jobs", "Background jobs"),
    ("/admin/settings", "Project settings"),
    ("/admin/sign-in-providers", "Sign-in providers"),
    ("/admin/server", "Server status"),
    ("/admin/users", "Users"),
    ("/admin/users/u1", "User"),
    ("/admin/users/new", "New user"),
    ("/admin/activity", "Activity"),
];

/// The addresses the sidebar links to, and whether it has the Settings entry (which opens the first page of the hub).
const SIDEBAR: &str = "({ links: [...document.querySelectorAll('.navbar a[href]')].map(e => e.getAttribute('href')), hub: !!document.querySelector('.navbar [data-testid=nav-hub]') })";

#[derive(serde::Deserialize)]
struct Sidebar {
    links: Vec<String>,
    hub: bool,
}

/// What the no-access screen shows: its heading and text, whether the hub or a page button is drawn, and the address.
const NO_ACCESS: &str = "({ title: document.querySelector('[data-testid=no-access] h2')?.textContent.trim() ?? '', text: document.querySelector('[data-testid=no-access] p')?.textContent.trim() ?? '', hub: !!document.querySelector('[data-testid=hub-nav]'), buttons: document.querySelectorAll('main .page-head .page-actions button').length, path: location.pathname })";

#[derive(serde::Deserialize)]
struct Closed {
    title: String,
    text: String,
    hub: bool,
    buttons: usize,
    path: String,
}

/// A browser signed in as the demo person `role`, at 1440 px, on the first page.
pub(super) async fn sign_in(base: &str, role: &str) -> Result<Admin, String> {
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    a.goto("/admin/").await?;
    a.sign_in(&format!("{role}@example.com"), crate::password::demo()).await?;
    a.wait("[data-testid=nav-articles]").await?;
    a.settled().await?;
    Ok(a)
}

/// One closed address: the no-access screen at that address, naming the page, with nothing of the page.
async fn closed(a: &Admin, who: &str, (path, name): (&str, &str)) -> Result<(), String> {
    a.goto(path).await?;
    a.wait("[data-testid=no-access]").await.map_err(|e| format!("{who} at {path}: {e}"))?;
    let c: Closed = a.eval(NO_ACCESS).await?;
    let named = c.text.contains(&format!("“{name}”"));
    if c.title != "You don\u{2019}t have access to this page" || !named || c.hub || c.buttons != 0 || c.path != path {
        return Err(format!(
            "{who} at {path}: the screen says {:?} / {:?}, hub {}, {} page buttons, at {}",
            c.title, c.text, c.hub, c.buttons, c.path
        ));
    }
    Ok(())
}

/// The sidebar has nothing of management, and every closed address shows the no-access screen.
async fn areas(a: &Admin, who: &str) -> Result<(), String> {
    let bar: Sidebar = a.eval(SIDEBAR).await?;
    super::role_areas_look::header_row(a, who).await?;
    let open: Vec<&String> = bar.links.iter().filter(|l| CLOSED.iter().any(|(p, _)| p == l)).collect();
    if bar.hub || !open.is_empty() {
        return Err(format!("the {who}'s sidebar links to {open:?} (Settings entry: {})", bar.hub));
    }
    for page in CLOSED {
        closed(a, who, page).await?;
        if page.0 == "/admin/model" {
            super::role_areas_look::no_access(a, who).await?;
        }
    }
    Ok(())
}

/// The editor or the author: no management, and no admin-only page by its address.
async fn closed_to(base: &str, role: &str) -> Result<(), String> {
    let a = sign_in(base, role).await?;
    let result = areas(&a, role).await;
    a.close().await;
    result
}

/// The pages of the Settings hub, as test ids in the order the hub lists them (the groups of `admin/src/app/shell/groups.rs`). The admin's test
/// `the_self_test_names_every_page_of_the_hub` ties this list to the navigation entries and fails while a page is missing or out of place.
pub(super) const HUB: [&str; 9] = [
    "nav-model",
    "nav-roles",
    "nav-policies",
    "nav-tokens",
    "nav-webhooks",
    "nav-settings",
    "nav-providers",
    "nav-jobs",
    "nav-server",
];

/// Reads the test ids of the hub's entries, as the admin sees them.
const HUB_LINKS: &str = "[...document.querySelectorAll('[data-testid=hub-nav] a.hub-link')].map(e => e.dataset.testid)";

/// The admin still has Users, Activity and the Settings entry, the hub lists every setup page and the data model opens.
async fn admin(base: &str) -> Result<(), String> {
    let a = sign_in(base, "admin").await?;
    let result = async {
        for id in ["nav-users", "nav-activity", "nav-hub"] {
            a.wait(&format!(".navbar [data-testid={id}]")).await?;
        }
        a.goto("/admin/model").await?;
        a.wait("[data-testid=new-collection]").await?;
        a.wait("[data-testid=hub-nav]").await?;
        let hub: Vec<String> = a.eval(HUB_LINKS).await?;
        if a.count("[data-testid=no-access]").await != 0 {
            return Err("the admin sees the no-access banner at /admin/model, where the whole hub is theirs".to_string());
        }
        if let Some(why) = hub_difference(&hub, &HUB) {
            return Err(format!("the admin's hub: {why}"));
        }
        Ok(())
    }
    .await;
    a.close().await;
    result
}

/// How the hub the admin sees differs from `expected`: the ids that are extra, the ids that are missing, and the first place where the order
/// differs; `None` when the two are the same list.
fn hub_difference(found: &[String], expected: &[&str]) -> Option<String> {
    let extra: Vec<&String> = found.iter().filter(|f| !expected.contains(&f.as_str())).collect();
    let missing: Vec<&&str> = expected.iter().filter(|e| !found.iter().any(|f| f == *e)).collect();
    let first = found.iter().zip(expected).position(|(f, e)| f != e);
    if extra.is_empty() && missing.is_empty() && first.is_none() && found.len() == expected.len() {
        return None;
    }
    let order = first.map(|i| format!("; the first difference in order is at place {}: {:?}, expected {:?}", i + 1, found[i], expected[i]));
    Some(format!("it lists {found:?}, expected {expected:?} (extra {extra:?}, missing {missing:?}){}", order.unwrap_or_default()))
}

async fn run(base: &str) -> Result<String, String> {
    closed_to(base, "editor").await?;
    closed_to(base, "author").await?;
    admin(base).await?;
    super::role_areas_shots::take(base).await?;
    Ok(format!(
        "the editor and the author have no management in the sidebar, and the {} addresses only an administrator may use show \"You don’t have access to this page\" with the page's name, no hub and no page button; the admin keeps Users, Activity, the Settings entry and the {} pages of the hub",
        CLOSED.len(),
        HUB.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(list: &[&str]) -> Vec<String> {
        list.iter().copied().map(String::from).collect()
    }

    #[test]
    fn the_hub_difference_names_extra_ids_and_the_first_place_the_order_differs() {
        assert_eq!(hub_difference(&found(&HUB), &HUB), None);
        let extra = hub_difference(&found(&["nav-model", "nav-roles", "nav-new"]), &HUB).unwrap_or_default();
        assert!(extra.contains("extra [\"nav-new\"]"), "{extra}");
        let mut swapped = found(&HUB);
        swapped.swap(1, 2);
        let said = hub_difference(&swapped, &HUB).unwrap_or_default();
        assert!(said.contains("place 2") && said.contains("nav-tokens"), "{said}");
    }
}
