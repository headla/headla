//! What a person whose grants on people are limited to some fields is offered beside the form of one person (issue #1480): the form of a new
//! person, the header of a person who is invited or locked, and the members of a role. The closest step is `people-fields`
//! (`users/field_rules.rs`), which limits the grant in the Access table and then works on the page of one active person; this one gives the
//! grants through the API, opens other pages and locks an account, for which it saves a project setting, so it is a file of its own.
//!
//! The person who holds the role "Front desk" changes the names and the status of people. While they may add people with an address only,
//! "New user" is offered, the form has the address and an invite that cannot be unticked, with the reason, and nothing they cannot fill in; the
//! invite is sent. While their list leaves the address out, there is no button and no form, and the notice says that a new person needs an address. The pages of an invited and of a
//! locked person have no menu and no "Send the invite again", which the administrator finds there. The members of the role are a list
//! without a way to add or remove. Pictures at 1440 and 390 px go to `shots/review-1480/`. What the step makes is removed on every path.

use super::manager_kit::{self as kit, Made, Spec};
use super::people_fields::grant;
use crate::clean::{self, Names};
use crate::driver::Admin;
use crate::steps::auth::{account_lock, accounts::PASSWORD};
use crate::target::{Request, Target};
use serde_json::json;

crate::steps::auto_step!("limited-people-grants", 99, |c, r| {
    let (began, made) = (std::time::Instant::now(), Made::beside(OURS));
    let work = run(c.target, c.base, &made);
    kit::finish("limited-people-grants", r, (c.target, &made, began), work).await;
});

/// The person at the desk: the lists of their grants to add and to change people are given in [`run`].
const MAKE: Spec = Spec {
    email: "limited-grants-desk@example.com",
    role: "Front desk",
    grants: &[("headla:roles", "select"), ("headla:users", "select")],
};

/// Invited with the role of the desk, so no role of theirs closes anything: only the list does.
const INVITED: &str = "limited-grants-invited@example.com";
/// Invited with a role the desk has no right to.
const INVITED_EDITOR: &str = "limited-grants-editor@example.com";
const LOCKED: &str = "limited-grants-locked@example.com";
/// The person the desk adds in the browser.
const ADDED: &str = "limited-grants-added@example.com";
const OURS: Names<'static> = Names { users: &[ADDED], ..Names::NONE };

const NOTE: &str = "[data-testid=user-fields-limited]";
const NEW: &str = "button[aria-label='New user']";

/// Open `path` and wait for `ready`.
async fn open(a: &Admin, path: &str, ready: &str) -> Result<(), String> {
    a.goto(path).await?;
    a.wait(ready).await?;
    a.settled().await
}

/// None of `gone` is on the page `at`.
async fn without(a: &Admin, at: &str, gone: &[&str]) -> Result<(), String> {
    for selector in gone {
        let n = a.count(selector).await;
        if n != 0 {
            return Err(format!("{at} has {n} of {selector}"));
        }
    }
    Ok(())
}

/// The boxes of the form of a new person that are locked, by test id (a role box as `role`), and whether the invite is ticked.
const FORM: &str = "(() => { const box = e => e.dataset.testid.startsWith('user-role-') ? 'role' : e.dataset.testid; \
    const all = [...document.querySelectorAll('[data-testid=user-tab-profile] :is(input, [role=checkbox])')]; \
    return { locked: [...new Set(all.filter(e => e.matches(':disabled')).map(box))], open: [...new Set(all.filter(e => !e.matches(':disabled')).map(box))], \
      hints: all.filter(e => e.matches(':disabled') && e.placeholder).map(e => e.placeholder), asks: document.querySelector('[data-testid=user-tab-profile]').innerText.includes('Tick at least one role'), \
      invites: document.querySelector('[data-testid=user-invite]')?.getAttribute('aria-checked') === 'true' }; })()";

#[derive(Debug, serde::Deserialize)]
struct Form {
    locked: Vec<String>,
    open: Vec<String>,
    /// The examples in locked boxes, where they read as what is stored.
    hints: Vec<String>,
    /// Whether the form asks for a role though every role box is locked.
    asks: bool,
    invites: bool,
}

/// With the address alone in the list a person is added by an invite: its box stays ticked, no password is asked, and the save works.
async fn invites_only(a: &Admin) -> Result<(), String> {
    open(a, "/admin/users", "[data-testid=user-row]").await?;
    a.click(NEW).await?;
    a.wait("[data-testid=user-invite]").await?;
    a.settled().await?;
    let f: Form = a.eval(FORM).await?;
    if f.open != ["user-email"] || f.locked != ["user-invite"] || !f.invites || !f.hints.is_empty() || f.asks {
        return Err(format!("the form of a new person with the address alone: {f:?}"));
    }
    let why = a.text("[data-testid=invite-note]").await?;
    if !why.contains("Your role does not let you set a password, so a new user always gets an invite.") {
        return Err(format!("the locked invite box says {why:?}"));
    }
    let notes = a.count(NOTE).await;
    if notes != 1 {
        return Err(format!("the form of a new person has {notes} notes about the list"));
    }
    without(a, "the form that invites", &["[data-testid=page-read-only]", "[data-testid=user-password]", "[data-testid=user-roles]", "[data-testid=user-first-name]"]).await?;
    kit::pictured(a, (1480, "new-person-invite")).await?;
    a.set_value("[data-testid=user-email]", ADDED).await?;
    a.click("[data-testid=user-save]").await?;
    a.wait("[data-testid=invited-note]").await
}

/// With a list that leaves the address out nobody can be added: no button, and the page says why in place of the form.
async fn no_address(a: &Admin) -> Result<(), String> {
    open(a, "/admin/users", "[data-testid=user-row]").await?;
    without(a, "the list of people", &[NEW]).await?;
    open(a, "/admin/users/new", "[data-testid=page-read-only]").await?;
    let said = a.text("[data-testid=page-read-only]").await?;
    if !said.contains("You cannot add a user") || !said.contains("A new user needs an email address, and your role does not let you set it.") {
        return Err(format!("the page without a form says {said:?}"));
    }
    without(a, "the page without a form", &["[data-testid=user-save]", "[data-testid=user-tab-profile]", "main :is(input, [role=checkbox])", NOTE]).await?;
    kit::pictured(a, (1480, "new-person-closed")).await
}

/// The pages of the people `invited` and `locked`: nothing on them sends an invite or lifts a lock.
async fn no_actions(a: &Admin, invited: &[&str], locked: &str) -> Result<(), String> {
    const GONE: [&str; 3] = ["[data-testid=page-menu]", "[data-testid=resend-invite]", "[data-testid=unlock-account]"];
    for id in invited {
        open(a, &format!("/admin/users/{id}"), "[data-testid=invited-note]").await?;
        without(a, "the page of an invited person", &GONE).await?;
        let note = a.text("[data-testid=invited-note]").await?;
        if note.contains("Use the menu") {
            return Err(format!("the note names a menu that is not there: {note:?}"));
        }
    }
    without(a, "the page of a person with a locked address", &["[data-testid=user-tab-profile] .req"]).await?;
    kit::pictured(a, (1480, "invited")).await?;
    open(a, &format!("/admin/users/{locked}"), "[data-testid=user-status]").await?;
    without(a, "the page of a locked person", &GONE).await
}

/// The members of the role `id`: the person at the desk is listed, with no way to add or remove.
async fn members(a: &Admin, id: &str) -> Result<(), String> {
    open(a, &format!("/admin/roles/{id}"), "[data-testid=tab-members]").await?;
    a.click("[data-testid=tab-members]").await?;
    a.wait("[data-testid=member-row]").await?;
    a.settled().await?;
    without(a, "the members of a role", &["[data-testid=member-pick]", "[data-testid=member-row] button"]).await?;
    kit::pictured(a, (1480, "members")).await
}

/// The administrator finds what the desk does not: the invite again and the lift of the lock, each in the menu of its page.
async fn as_admin(a: &Admin, invited: &str, locked: &str) -> Result<(), String> {
    for (id, entry) in [(invited, "resend-invite"), (locked, "unlock-account")] {
        open(a, &format!("/admin/users/{id}"), "[data-testid=page-menu]").await?;
        a.open_menu("[data-testid=page-menu]", &format!("[data-testid=page-menu-list] [data-testid={entry}]")).await?;
        a.press("Escape").await?;
    }
    Ok(())
}

/// Everything the desk finds, first with a list to add people that has the address only, then with one that lacks it.
async fn desk(t: &Target, a: &Admin, role: &str, (invited, locked): (&[&str], &str)) -> Result<(), String> {
    let token = kit::admin(t).await?;
    invites_only(a).await?;
    no_actions(a, invited, locked).await?;
    members(a, role).await?;
    grant(t, &token, (role, "headla:users", "insert"), json!(["first_name", "password"])).await?;
    no_address(a).await
}

async fn run(t: &Target, base: &str, made: &Made) -> Result<String, String> {
    let token = kit::admin(t).await?;
    clean::leftovers(t, &token, OURS).await?;
    let role = kit::seed(t, made, &MAKE).await?;
    grant(t, &token, (&role, "headla:users", "insert"), json!(["email"])).await?;
    grant(t, &token, (&role, "headla:users", "update"), json!(["first_name", "last_name", "status"])).await?;
    let invited = kit::invite(t, made, INVITED, &role).await?;
    let editor = kit::invite(t, made, INVITED_EDITOR, "editor").await?;
    let locked = kit::add(t, made, LOCKED, &role).await?;
    account_lock::lock_account(t, &token, (LOCKED, &locked)).await?;
    let a = kit::open_as(base, MAKE.email, PASSWORD).await?;
    let found = desk(t, &a, &role, (&[&editor, &invited], &locked)).await;
    a.close().await;
    found?;
    let a = kit::open_as(base, "admin@example.com", crate::password::demo()).await?;
    let found = as_admin(&a, &invited, &locked).await;
    a.close().await;
    found.map_err(|e| format!("as the admin: {e}"))?;
    let people = t.call(Request::new("GET", "/users").token(Some(&token))).await;
    let added = people.data().as_array().into_iter().flatten().find(|p| p["email"] == ADDED).map(|p| p["status"].clone());
    if added != Some(json!("invited")) {
        return Err(format!("the person the desk added has the status {added:?}"));
    }
    Ok("a role that may set only the address of a new person invites one, with the invite box locked and no password box; one that may not set the address finds no New user button and, at its address, the reason in place of a form; the pages of an invited and a locked person have no menu and no closed invite button for a grant limited to some fields, which the admin finds there; the members of a role are a list without Add or Remove".into())
}
