//! The pages of the admin ask only for what the person may read (issue #1574): a request the server refuses is a failed authorization in the
//! security log (`authz_fail`), and a person who only opens a page has tried nothing they may not do. The closest check is `nothing_refused`
//! (`role_content_history.rs`), which opens an item as the demo author; it cannot be extended, because these pages need people whose roles open
//! one part of the management and not the parts beside it, which no demo person has.
//!
//! * **activity log and project settings**: the Activity page (with an entry that names an API token) and the project settings with their panel;
//! * **roles**: the list of roles, and the page of a role with its panel;
//! * **people, API tokens and project settings, but no roles**: the page of the API tokens, the one of the sign-in providers, and the list of
//!   people, the page of a person with its panel and the form of a new one, which work without a column, a tab or a line of roles (issue #1759).
//!
//! What such a person may not read is told in words: no page shows an id, or calls people it cannot name deleted, and the values of a phone's
//! cards stand clear of their labels. Each page also has to have asked for its own data, so a check that sees no request fails. Pictures go to
//! `shots/review-<issue>/`.

use super::role_content_history::answered;
use crate::clean::Names;
use crate::driver::Admin;
use crate::steps::auth::accounts::PASSWORD;
use crate::steps::users::manager_kit::{self as kit, Made, Spec};
use crate::target::{Request, Target};
use serde_json::json;

crate::steps::auto_step!("pages-ask-what-they-may", 94, |c, r| {
    let (began, made) = (std::time::Instant::now(), Made::beside(OURS));
    let work = run(c.target, c.base, &made);
    kit::finish("pages-ask-what-they-may", r, (c.target, &made, began), work).await;
});

const LOG_READER: Spec = Spec {
    email: "ask-log@example.com",
    role: "Asks 1574 log",
    grants: &[("headla:activity", "select"), ("headla:settings", "select")],
};
const ROLE_READER: Spec = Spec { email: "ask-roles@example.com", role: "Asks 1574 roles", grants: &[("headla:roles", "select")] };
const KEEPER: Spec = Spec {
    email: "ask-keeper@example.com",
    role: "Asks 1574 keeper",
    grants: &[
        ("headla:users", "select"),
        ("headla:users", "insert"),
        ("headla:tokens", "select"),
        ("headla:settings", "select"),
        ("headla:settings", "update"),
    ],
};

/// The API token whose making the newest entry of the activity names.
const TOKEN: &str = "Asks 1574 token";
const OURS: Names<'static> = Names { tokens: &[TOKEN], ..Names::NONE };

/// The button of the page that opens the right panel.
const PANEL: &str = "[data-testid=toggle-aside]";

/// A page to open: its address, what shows that its data is in, the end of the request it reads its data with, and what its panel shows once
/// its facts are in (none: the page has no facts beside it).
struct Page<'a> {
    path: &'a str,
    ready: &'a str,
    asks: &'a str,
    panel: Option<&'a str>,
    /// The issue whose review the picture is for, and its name.
    picture: (u32, &'a str),
}

/// What the page tells wrongly about what the person may not read: an id, or a deleted person.
const UNTOLD: &str = "(() => { const said = document.querySelector('main').innerText; \
  return [...(said.match(/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f-]{22}/g) || []), ...(said.match(/deleted user/g) || [])]; })()";

/// The cells of a phone's cards whose value is under 14 px from the end of its label, and the cards whose one-line cells differ in height
/// (a first line with a link is 44 px high; the link lies over its whole cell and is no value).
const CARDS: &str = "(() => { const px = parseFloat, out = []; for (const row of document.querySelectorAll('.dt-body-row')) { \
  const cells = [...row.querySelectorAll('.dt-cell[data-label]')].filter(c => c.getClientRects().length && c.children.length); \
  for (const c of cells) { const s = getComputedStyle(c), b = getComputedStyle(c, '::before'); \
    const v = [...c.children].find(e => getComputedStyle(e).position !== 'absolute')?.getBoundingClientRect(); if (!v) continue; \
    const gap = v.left - c.getBoundingClientRect().left - px(s.paddingLeft) - px(b.width); \
    if (gap < 14 && !c.querySelector('.moment')) out.push(`${c.dataset.label}: ${Math.round(gap)} px`); } \
  const high = cells.filter(c => !c.classList.contains('dt-link-cell')).map(c => Math.round(c.getBoundingClientRect().height)); \
  if (Math.max(...high) - Math.min(...high) > 4) out.push(`lines of ${high.join(', ')} px`); } return out; })()";

/// The cards of the list on a phone, then the window at its first size again.
async fn cards(a: &Admin, path: &str) -> Result<(), String> {
    kit::sized(a, 390, 844).await?;
    let bad: Vec<String> = a.eval(CARDS).await?;
    kit::sized(a, 1440, 900).await?;
    if bad.is_empty() { Ok(()) } else { Err(format!("the cards of {path} at 390 px: {bad:?}")) }
}

/// The requests of this page that were refused, once the page is still and had time to send what it still wanted to.
async fn refused(a: &Admin) -> Result<Vec<String>, String> {
    a.settled().await?;
    a.frames(30).await?;
    answered(a, 403).await
}

/// `page`, with its panel open when it has one, reads its own data and sends no request that is refused.
async fn quiet(a: &Admin, page: Page<'_>) -> Result<(), String> {
    a.goto(page.path).await?;
    a.wait(page.ready).await?;
    if let Some(facts) = page.panel {
        if a.count(facts).await == 0 {
            a.click_ready(PANEL).await?;
        }
        a.wait(facts).await?;
    }
    let refused = refused(a).await?;
    if !refused.is_empty() {
        return Err(format!("{} sent requests that are refused: {refused:?}", page.path));
    }
    let read = answered(a, 200).await?;
    if !read.iter().any(|p| p.ends_with(page.asks)) {
        return Err(format!("{} was not seen to ask for {}: {read:?}", page.path, page.asks));
    }
    let untold: Vec<String> = a.eval(UNTOLD).await?;
    if !untold.is_empty() {
        return Err(format!("{} shows {untold:?}", page.path));
    }
    kit::pictured(a, page.picture).await
}

/// The Activity page, whose newest entry names an API token, and the project settings.
async fn log_reader(a: &Admin) -> Result<(), String> {
    let activity = Page { path: "/admin/activity", ready: "[data-testid=activity-row]", asks: "/activity", panel: None, picture: (1574, "activity") };
    quiet(a, activity).await?;
    let rows = a.text("[data-testid=activity-table]").await?;
    for told in ["API tokens", "Unknown person", "Project settings: Edit"] {
        if !rows.contains(told) {
            return Err(format!("no entry of the activity says {told:?}: {rows:?}"));
        }
    }
    let facts = Some("[data-testid=aside-facts] dd");
    quiet(a, Page { path: "/admin/settings", ready: ".settings-layout", asks: "/settings", panel: facts, picture: (1574, "settings") }).await
}

/// The list of roles, and the page of the role `id`.
async fn role_reader(a: &Admin, id: &str) -> Result<(), String> {
    quiet(a, Page { path: "/admin/roles", ready: "[data-testid^=role-row-]", asks: "/roles", panel: None, picture: (1574, "roles") }).await?;
    cards(a, "/admin/roles").await?;
    let (path, asks) = (format!("/admin/roles/{id}"), format!("/roles/{id}"));
    let facts = Some("[data-testid=aside-facts] dd");
    quiet(a, Page { path: &path, ready: "[data-testid=tab-members]", asks: &asks, panel: facts, picture: (1574, "role") }).await?;
    let said = a.text("[data-testid=plain-words]").await?;
    if said.contains("People with the role Asks 1574 roles can see") { Ok(()) } else { Err(format!("the role in plain words: {said:?}")) }
}

/// The API tokens, the sign-in providers, and the pages of people.
async fn keeper(a: &Admin, id: &str) -> Result<(), String> {
    quiet(a, Page { path: "/admin/tokens", ready: "[data-testid=token-row]", asks: "/tokens", panel: None, picture: (1574, "tokens") }).await?;
    let role = a.text("[data-testid=token-row]").await?;
    if !role.contains("Not shown") {
        return Err(format!("the token does not say that its role is not shown: {role:?}"));
    }
    cards(a, "/admin/tokens").await?;
    let providers = "[data-testid=providers-page]";
    quiet(a, Page { path: "/admin/sign-in-providers", ready: providers, asks: "/providers", panel: None, picture: (1574, "providers") }).await?;
    people(a, id).await
}

/// `text` names no roles: no word "Role" of a column, a tab or a line.
fn no_roles(place: &str, text: &str) -> Result<(), String> {
    if text.contains("Role") { Err(format!("{place} shows roles that may not be read: {text:?}")) } else { Ok(()) }
}

/// The list of people, the page of the person `id` with its panel, and the form of a new person: they work, and nothing of roles is there.
async fn people(a: &Admin, id: &str) -> Result<(), String> {
    let row = "[data-testid=user-row]";
    quiet(a, Page { path: "/admin/users", ready: row, asks: "/users", panel: None, picture: (1759, "users") }).await?;
    no_roles("the head of the list of people", &a.text("[data-testid=users-table] .dt-head").await?)?;
    cards(a, "/admin/users").await?;
    let (path, asks) = (format!("/admin/users/{id}"), format!("/users/{id}"));
    let facts = Some("[data-testid=aside-user] dd");
    quiet(a, Page { path: &path, ready: "[data-testid=user-email]", asks: &asks, panel: facts, picture: (1759, "person") }).await?;
    no_roles("the tabs of a person", &a.text("main [role=tablist]").await?)?;
    no_roles("the panel of a person", &a.text("[data-testid=aside-user]").await?)?;
    a.goto("/admin/users/new").await?;
    a.wait("[data-testid=user-email]").await?;
    let (sent, boxes) = (refused(a).await?, a.count("[data-testid=user-roles]").await);
    if !sent.is_empty() || boxes > 0 {
        return Err(format!("the form of a new person: refused {sent:?}, {boxes} groups of roles"));
    }
    kit::pictured(a, (1759, "new-person")).await
}

/// Run `check` in a browser signed in as the person of `spec`; the browser is closed whatever came of it.
async fn signed_in(base: &str, spec: &Spec, check: impl AsyncFnOnce(&Admin) -> Result<(), String>) -> Result<(), String> {
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    let done = async {
        a.goto("/admin/").await?;
        a.sign_in(spec.email, PASSWORD).await?;
        check(&a).await
    }
    .await;
    let page = a.path().await;
    a.close().await;
    done.map_err(|e| format!("{}: {e} (page {page:?})", spec.role))
}

async fn run(t: &Target, base: &str, made: &Made) -> Result<String, String> {
    kit::seed(t, made, &LOG_READER).await?;
    let role = kit::seed(t, made, &ROLE_READER).await?;
    kit::seed(t, made, &KEEPER).await?;
    let admin = kit::admin(t).await?;
    crate::clean::leftovers(t, &admin, OURS).await?;
    let token = Request::new("POST", "/tokens").token(Some(&admin)).body(json!({"name": TOKEN, "role": role}));
    let token = t.call(token).await;
    if token.status != 201 {
        return Err(format!("the API token: {} {}", token.status, token.text));
    }
    let person = kit::person(t, LOG_READER.email).await?;
    signed_in(base, &LOG_READER, log_reader).await?;
    signed_in(base, &ROLE_READER, async |a| role_reader(a, &role).await).await?;
    signed_in(base, &KEEPER, async |a| keeper(a, &person).await).await?;
    Ok("the activity, the settings, the roles, the people, the API tokens and the sign-in providers, with their panels, sent no request that is refused to people who may read only a part of the management".into())
}
