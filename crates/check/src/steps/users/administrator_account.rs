//! The page of an administrator hides what a user manager may not change (issue #1113). The closest step is `role-choices`
//! (`users/role_choices.rs`, #1107), which seeds a role and a person the same way but checks the role boxes; this one checks the fields,
//! the menu, the Sessions tab (no two-factor reset, no "Sign out devices", no sign-out on a session; the colleague's tab has the reset and "Sign out devices") and the selection of the user list, so it is a file of its own.
//!
//! The admin makes a role "Account manager" that may see roles and see, add, change and delete users, and a person who holds it. On the
//! page of the demo administrator that person finds the email, password and status fields disabled with a note, the first name open, no
//! "more" menu and no two-factor reset; on the page of a colleague with the same role every field, the menu and the reset are there (what
//! a role they do not hold closes is the step `sign-in-rights`). In the list the
//! administrator's row has no selection box and "select all" ticks only the other rows. The admin finds all of it open. A person
//! who may see and delete users but not change them is told that the administrator's page is read-only, since Delete is not offered there;
//! on the editor's page, where it is, they are not (issue #1204). Pictures of the administrator's page and of the list at 1440 and 390 px go
//! to `shots/review-1113/`, of the read-only page to `shots/review-1204/`. The roles and the people are removed on every path.

use super::manager_kit::{self as kit, Made, Spec};
use crate::driver::Admin;
use crate::target::Target;

crate::steps::auto_step!("administrator-account", 97, |c, r| {
    let (began, made) = (std::time::Instant::now(), Made::default());
    let work = run(c.target, c.base, &made);
    kit::finish("administrator-account", r, (c.target, &made, began), work).await;
});

/// The person who manages users: see roles (the form lists them), see, add, change and delete people; never change roles.
const MAKE: Spec = Spec {
    email: "administrator-account-manager@example.com",
    role: "Account manager",
    grants: &[
        ("headla:roles", "select"),
        ("headla:users", "select"),
        ("headla:users", "insert"),
        ("headla:users", "update"),
        ("headla:users", "delete"),
    ],
};

/// Another person with the role of the manager: nothing of their account is closed to the manager.
const COLLEAGUE: &str = "administrator-account-colleague@example.com";

/// The person who may see and delete users, and change none (issue #1204).
const REMOVER: Spec = Spec {
    email: "administrator-account-remover@example.com",
    role: "Account remover",
    grants: &[("headla:roles", "select"), ("headla:users", "select"), ("headla:users", "delete")],
};

/// What the profile of a person shows: whether each field is disabled, the note, and whether the menu and the reset are there.
const PAGE: &str = "(() => { const off = s => { const e = document.querySelector(s); if (!e) return null; \
        const i = e.matches('input,select,button,textarea') ? e : e.querySelector('input,select,button,textarea'); \
        return !!(i && i.matches(':disabled')) || e.getAttribute('aria-disabled') === 'true'; }; \
    const note = document.querySelector('[data-testid=administrator-account-note]'); \
    const only = document.querySelector('[data-testid=page-read-only]'); \
    return { read_only: only ? only.innerText.trim() : '', email: off('[data-testid=user-email]'), password: off('[data-testid=user-password]'), status: off('[data-testid=user-status]'), \
      first: off('[data-testid=user-first-name]'), note: note ? note.innerText.trim() : '', \
      menu: !!document.querySelector('[data-testid=page-menu]'), save: !!document.querySelector('[data-testid=user-save]') }; })()";

#[derive(serde::Deserialize)]
struct Page {
    /// The words of the read-only notice; empty without one.
    read_only: String,
    email: Option<bool>,
    password: Option<bool>,
    status: Option<bool>,
    first: Option<bool>,
    note: String,
    menu: bool,
    save: bool,
}

/// The profile of the open person page, once its fields are drawn.
async fn page(a: &Admin, id: &str) -> Result<Page, String> {
    a.goto(&format!("/admin/users/{id}")).await?;
    a.wait("[data-testid=user-email]").await?;
    a.settled().await?;
    a.eval(PAGE).await
}

/// The three fields are disabled with the note, the first name is open and the menu is gone; or all of it is the other way round.
fn judge(p: &Page, closed: bool, at: &str) -> Result<(), String> {
    let fields = [p.email, p.password, p.status].map(|f| f == Some(true));
    if fields.iter().any(|f| *f != closed) || p.first != Some(false) || !p.save {
        return Err(format!("{at}: email, password, status disabled: {fields:?} (want {closed}), first name disabled {:?}, Save there: {}", p.first, p.save));
    }
    if p.note.contains("Only an administrator") != closed {
        return Err(format!("{at}: the note reads {:?}, with closed = {closed}", p.note));
    }
    if !p.read_only.is_empty() {
        return Err(format!("{at}: a page whose names may be changed says {:?}", p.read_only));
    }
    if p.menu == closed {
        return Err(format!("{at}: the more menu is there: {} (closed = {closed})", p.menu));
    }
    Ok(())
}

/// A page read by a person who may delete people but not change them: every field is disabled and there is no Save. The page of an
/// administrator (`closed`) offers no Delete either, so it says that it is read-only, once; any other page has the menu and no notice.
fn judge_read(p: &Page, closed: bool, at: &str) -> Result<(), String> {
    if [p.email, p.status, p.first] != [Some(true); 3] || p.password.is_some() || p.save {
        return Err(format!("{at}: email, status, first name disabled: {:?}, a password field: {}, Save there: {}", [p.email, p.status, p.first], p.password.is_some(), p.save));
    }
    if p.read_only.contains("You can only read this user") != closed || p.menu == closed || !p.note.is_empty() {
        return Err(format!("{at}: the read-only notice reads {:?}, the more menu is there: {}, the note reads {:?} (closed = {closed})", p.read_only, p.menu, p.note));
    }
    Ok(())
}

/// Whether the menu has the entry `entry`; opens the menu first.
async fn menu_has(a: &Admin, entry: &str) -> Result<bool, String> {
    a.open_menu("[data-testid=page-menu]", "[data-testid=page-menu-list]").await?;
    a.eval(&format!("!!document.querySelector('[data-testid={entry}]')")).await
}

/// What the Sessions tab offers: the reset of two-factor sign-in, "Sign out devices" and a sign-out button on any session row.
#[derive(serde::Deserialize)]
struct Offers {
    reset: bool,
    everywhere: bool,
    each: bool,
}

/// What the Sessions tab of the open person page offers.
async fn offers(a: &Admin) -> Result<Offers, String> {
    a.click("[data-testid=tab-sessions]").await?;
    a.wait("[data-testid=user-sessions]").await?;
    a.settled().await?;
    a.eval("({ reset: !!document.querySelector('[data-testid=reset-two-factor]'), everywhere: !!document.querySelector('[data-testid=signout-everywhere]'), \
        each: !!document.querySelector('[data-testid^=session-signout-]') })").await
}

/// The rows of the user list: per email, whether it has a selection box.
const BOXES: &str = "[...document.querySelectorAll('[data-testid=user-row]')].map(r => ({ text: r.innerText, \
    box: !!r.querySelector('[data-testid=select-row]') }))";

#[derive(serde::Deserialize)]
struct ListRow {
    text: String,
    #[serde(rename = "box")]
    has_box: bool,
}

/// The list: the administrator's row has a box exactly when `admin_box`, every other row has one, and "select all" ticks the rows that
/// have a box and no other.
async fn list(a: &Admin, admin_box: bool, at: &str) -> Result<(), String> {
    a.goto("/admin/users").await?;
    a.wait("[data-testid=user-row] [data-testid=select-row]").await?;
    a.settled().await?;
    let rows: Vec<ListRow> = a.eval(BOXES).await?;
    let find = |email: &str| rows.iter().find(|r| r.text.contains(email)).ok_or_else(|| format!("{at}: no row for {email}"));
    if find("admin@example.com")?.has_box != admin_box || !find("editor@example.com")?.has_box {
        return Err(format!("{at}: the box of the administrator's row is {} (want {admin_box}), the editor's row has one: {}", find("admin@example.com")?.has_box, find("editor@example.com")?.has_box));
    }
    a.click("[data-testid=select-all]").await?;
    a.settled().await?;
    let ticked: usize = a.eval("[...document.querySelectorAll('[data-testid=select-row]')].filter(b => b.getAttribute('aria-checked') === 'true').length").await?;
    let boxes = rows.iter().filter(|r| r.has_box).count();
    if ticked != boxes {
        return Err(format!("{at}: select all ticked {ticked} rows, {boxes} have a box"));
    }
    Ok(())
}

/// The look of the administrator's page: the note starts where the label of the email field starts, no text is cut off, and on a phone
/// every field is 44 px high.
const LOOK: &str = "(() => { const out = [], n = document.querySelector('[data-testid=administrator-account-note]'), \
    l = document.querySelector('[data-testid=user-email]').closest('.field')?.querySelector('label, .label'); \
    if (n && l && Math.abs(n.getBoundingClientRect().left - l.getBoundingClientRect().left) > 1) out.push('the note does not start at the left edge of the labels'); \
    if (n && n.scrollWidth > n.clientWidth + 1) out.push('the note is cut off'); \
    ['user-email', 'user-password', 'user-status'].forEach(t => { const e = document.querySelector('[data-testid=' + t + ']'); \
      const box = (e.closest('.select-box') || e).getBoundingClientRect(); if (innerWidth <= 600 && box.height < 43.5) out.push(t + ' is ' + Math.round(box.height) + ' px high'); }); \
    return out; })()";

/// The pictures of the administrator's page and of the list at 1440 and 390 px, after the measured look of the page.
async fn shoot(a: &Admin, dir: &std::path::Path, id: &str) -> Result<(), String> {
    for (w, h) in [(1440u32, 900u32), (390, 844)] {
        kit::sized(a, w, h).await?;
        page(a, id).await?;
        let faults: Vec<String> = a.eval(LOOK).await?;
        if let Some(first) = faults.first() {
            return Err(format!("the administrator's page at {w} px: {first} ({} faults)", faults.len()));
        }
        a.screenshot(&dir.join(format!("administrator-account-page-{w}x{h}.png"))).await?;
        list(a, false, "the picture of the list").await?;
        a.screenshot(&dir.join(format!("administrator-account-list-{w}x{h}.png"))).await?;
    }
    a.resize(1440, 900).await
}

/// The manager's checks on both pages and the list, then the admin's on the same.
async fn people(base: &str, (admin_id, editor_id, colleague_id): (&str, &str, &str)) -> Result<String, String> {
    let dir = crate::shots::review_dir(1113).await?;
    let a = kit::open_as(base, MAKE.email, crate::steps::auth::accounts::PASSWORD).await?;
    let result = async {
        judge(&page(&a, admin_id).await?, true, "the page of the administrator")?;
        let o = offers(&a).await.map_err(|e| format!("the Sessions tab of the administrator: {e}"))?;
        if o.reset || o.everywhere || o.each {
            return Err(format!("the Sessions tab of the administrator offers the two-factor reset: {}, Sign out devices: {}, a sign-out on a session: {}", o.reset, o.everywhere, o.each));
        }
        judge(&page(&a, colleague_id).await?, false, "the page of the colleague")?;
        let o = offers(&a).await.map_err(|e| format!("the Sessions tab of the colleague: {e}"))?;
        if !o.reset || !o.everywhere {
            return Err(format!("the Sessions tab of the colleague offers the two-factor reset: {} and Sign out devices: {} (want both)", o.reset, o.everywhere));
        }
        page(&a, colleague_id).await?;
        if !menu_has(&a, "delete-user").await? {
            return Err("the menu of the colleague's page has no delete-user".into());
        }
        list(&a, false, "the list of the manager").await?;
        shoot(&a, &dir, admin_id).await
    }
    .await;
    a.close().await;
    result?;
    let a = kit::open_as(base, "admin@example.com", crate::password::demo()).await?;
    let result = async {
        judge(&page(&a, editor_id).await?, false, "the page of the editor, as the admin")?;
        judge(&page(&a, admin_id).await?, false, "the page of the administrator, as the admin")?;
        list(&a, true, "the list of the admin").await
    }
    .await;
    a.close().await;
    result?;
    Ok("a person who manages users finds the email, password and status of the administrator disabled with a note, no menu and no two-factor reset, and no selection box on the administrator's row; the page of a colleague with the same role and the admin's own pages are open".into())
}

/// The checks of the person who may delete people but not change them, on both pages, with pictures of the administrator's.
async fn remover(base: &str, (admin_id, editor_id): (&str, &str)) -> Result<(), String> {
    let dir = crate::shots::review_dir(1204).await?;
    let a = kit::open_as(base, REMOVER.email, crate::steps::auth::accounts::PASSWORD).await?;
    let result = async {
        judge_read(&page(&a, editor_id).await?, false, "the page of the editor, as one who may only delete")?;
        if !menu_has(&a, "delete-user").await? {
            return Err("the menu of the editor's page has no delete-user for one who may delete".into());
        }
        for (w, h) in [(1440u32, 900u32), (390, 844)] {
            kit::sized(&a, w, h).await?;
            judge_read(&page(&a, admin_id).await?, true, &format!("the page of the administrator at {w} px, as one who may only delete"))?;
            a.screenshot(&dir.join(format!("administrator-read-only-{w}x{h}.png"))).await?;
        }
        Ok(())
    }
    .await;
    a.close().await;
    result
}

/// Seed, then check the three people.
async fn run(t: &Target, base: &str, made: &Made) -> Result<String, String> {
    let own = kit::seed(t, made, &MAKE).await?;
    let colleague = kit::add(t, made, COLLEAGUE, &own).await?;
    kit::seed(t, made, &REMOVER).await?;
    let ids = (kit::person(t, "admin@example.com").await?, kit::person(t, "editor@example.com").await?);
    let said = people(base, (&ids.0, &ids.1, &colleague)).await?;
    remover(base, (&ids.0, &ids.1)).await?;
    Ok(format!("{said}; one who may delete but not change people is told that the administrator's page is read-only"))
}
