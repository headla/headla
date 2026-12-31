//! The page of a person closes what they sign in with to a user manager who has no right to one of their roles (issue #1193). The closest
//! step is `administrator-account` (`users/administrator_account.rs`, #1113), which checks the account of an administrator, closed as a
//! whole and with no menu; here a part of the account is closed and its controls stay with a reason, so it is a file of its own.
//!
//! The admin makes a role "People manager" that may see roles and see, add and change users (not change roles), a person who holds it and an
//! invited person with the role Editor. On the page of the demo editor the manager finds the email address, the password and the reset of
//! two-factor sign-in disabled with a reason that names the role and both ways to the right; the status, the names and "Sign out devices"
//! are open. On the page of the invited person "Send the invite again" stands disabled with such a reason under the note about the invite and
//! not in a menu, and a new name is saved. A person of the role "People reader", who may only see people, reads the invited person's page without a menu, and
//! its note names none. The admin finds all of it open. Each closed box has a lock in it and its reason right under it, each closed button its
//! reason beside or under it (measured in `LOOK`). Pictures at 1440 and 390 px go to `shots/review-1193/`. The roles and
//! the people are removed on every path.

use super::manager_kit::{self as kit, Made, Spec};
use crate::driver::Admin;
use crate::target::Target;

crate::steps::auto_step!("sign-in-rights", 98, |c, r| {
    let (began, made) = (std::time::Instant::now(), Made::default());
    let work = run(c.target, c.base, &made);
    kit::finish("sign-in-rights", r, (c.target, &made, began), work).await;
});

/// The person who manages users: see roles (the form lists them), see, add and change people; never change roles.
const MAKE: Spec = Spec {
    email: "sign-in-rights-manager@example.com",
    role: "People manager",
    grants: &[("headla:roles", "select"), ("headla:users", "select"), ("headla:users", "insert"), ("headla:users", "update")],
};

/// The person who may only see people: nothing on the page changes anything, so nothing is refused either.
const READER: Spec = Spec {
    email: "sign-in-rights-reader@example.com",
    role: "People reader",
    grants: &[("headla:roles", "select"), ("headla:users", "select")],
};

const INVITED: &str = "inga@example.com";
/// What every reason ends with: both ways to the right, the second as the permissions table names it. Each starts with what it is about.
const RIGHT: &str = "you need the role \"Editor\" or the right to edit \"Roles & permissions\".";
const ADDRESS: &str = "To change this address,";
const NEW_ONE: &str = "To set a password,";
const TWO_FACTOR: &str = "To reset it,";
const SEND: &str = "To send it,";
const RESEND: &str = "[data-testid=resend-invite]";
const RESET: &str = "[data-testid=reset-two-factor]";

/// One control: whether it is on the page, whether it is disabled, and the text `aria-describedby` points at.
#[derive(serde::Deserialize)]
struct Control {
    there: bool,
    disabled: bool,
    why: String,
}

async fn control(a: &Admin, selector: &str) -> Result<Control, String> {
    a.eval(&format!(
        "(() => {{ const e = document.querySelector('{selector}'); if (!e) return {{ there: false, disabled: false, why: '' }}; \
         const i = e.matches('input,select,button') ? e : e.querySelector('input,select,button') || e; \
         return {{ there: true, disabled: !!i.disabled, why: (document.getElementById(i.getAttribute('aria-describedby') || '-')?.innerText || '').trim() }}; }})()"
    ))
    .await
}

/// The control is there, and either open without a reason or disabled with the reason that starts with `about`.
async fn expect(a: &Admin, selector: &str, closed: bool, about: &str) -> Result<(), String> {
    let c = control(a, selector).await?;
    let why = if closed { format!("{about} {RIGHT}") } else { String::new() };
    if !c.there || c.disabled != closed || c.why != why {
        return Err(format!("{selector} is there: {}, disabled: {}, with the reason {:?} (want disabled: {closed})", c.there, c.disabled, c.why));
    }
    Ok(())
}

/// Open the page of the person `id`.
async fn page(a: &Admin, id: &str) -> Result<(), String> {
    a.goto(&format!("/admin/users/{id}")).await?;
    a.wait("[data-testid=user-email]").await?;
    a.settled().await
}

async fn sessions(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=tab-sessions]").await?;
    a.wait(RESET).await?;
    a.settled().await
}

/// The page of the editor: what they sign in with is closed (or not), and the rest is open.
async fn editor_page(a: &Admin, id: &str, closed: bool) -> Result<(), String> {
    page(a, id).await?;
    for (field, about) in [("user-email", ADDRESS), ("user-password", NEW_ONE)] {
        expect(a, &format!("[data-testid={field}]"), closed, about).await?;
    }
    // A closed box has nothing to show or hide.
    let toggles = a.count("[data-testid=user-password-toggle]").await;
    if (toggles == 0) != closed {
        return Err(format!("the password box has {toggles} buttons that show it (it is closed: {closed})"));
    }
    let hinted = a.text("[data-testid=user-tab-profile]").await?.contains("Leave empty to keep");
    if hinted == closed {
        return Err(format!("the page says how to keep the password: {hinted} (the password is closed: {closed})"));
    }
    for field in ["user-status", "user-first-name", "user-save"] {
        expect(a, &format!("[data-testid={field}]"), false, "").await?;
    }
    sessions(a).await?;
    expect(a, RESET, closed, TWO_FACTOR).await?;
    expect(a, "[data-testid=signout-everywhere]", false, "").await
}

/// The note of an invited person names the menu only to who can send the invite again from it.
async fn invited_note(a: &Admin, closed: bool) -> Result<(), String> {
    let note = a.text("[data-testid=invited-note]").await?;
    if !note.starts_with("Invited: waiting") || note.contains("Use the menu") == closed {
        return Err(format!("the note of the invited person reads {note:?} (the invite is closed: {closed})"));
    }
    Ok(())
}

/// The page of the invited person: the invite is a closed button with its reason, no menu is left, and a new name is saved.
async fn invited_page(a: &Admin, id: &str) -> Result<(), String> {
    page(a, id).await?;
    expect(a, "[data-testid=user-email]", true, ADDRESS).await?;
    invited_note(a, true).await?;
    expect(a, RESEND, true, SEND).await?;
    let menus = a.count("[data-testid=page-menu]").await;
    if menus != 0 {
        return Err(format!("{menus} menus on the page of the invited person, with nothing in them to choose"));
    }
    a.set_value("[data-testid=user-first-name]", "Inga").await?;
    a.click("[data-testid=user-save]").await?;
    a.wait_toast("User saved").await
}

/// The measured look: each closed box has a lock inside its end and its reason right under it, at its left edge; each closed button starts at
/// the left edge of its card and its reason stands beside it on one centre line, or under it when there is no room; no reason is cut off.
/// "Sign out everywhere" ends at the right edge of the card. On a phone it is on the line of the title with the description on one line under it,
/// and the closed buttons fill the width and are 44 px high.
const LOOK: &str = "(() => { const out = [], id = t => document.querySelector('[data-testid=' + t + ']'), box = e => e.getBoundingClientRect(), phone = innerWidth <= 600; \
    const near = (a, b, by = 1) => Math.abs(a - b) <= by, middle = e => (box(e).top + box(e).bottom) / 2, why = e => document.getElementById(e?.getAttribute('aria-describedby') || '-'); \
    [...document.querySelectorAll('.locked-reason')].forEach(e => { if (e.scrollWidth > e.clientWidth + 1 || box(e).right > innerWidth || box(e).left < 0) out.push('a reason is cut off: ' + e.innerText); }); \
    ['user-email', 'user-password'].forEach(t => { const e = id(t); if (!why(e)) return; const frame = e.closest('.field-box') || e, w = box(why(e)), lock = e.closest('.locked-box')?.querySelector('.box-lock'); \
        if (w.top - box(frame).bottom < 2 || w.top - box(frame).bottom > 12 || !near(w.left, box(frame).left)) out.push('the reason of ' + t + ' is not right under it'); \
        if (!lock || !near(middle(lock), middle(frame)) || box(lock).right > box(frame).right - 6 || box(lock).left < box(frame).right - 40) out.push('no lock inside the end of ' + t); }); \
    ['reset-two-factor', 'resend-invite'].forEach(t => { const e = id(t); if (!why(e)) return; const b = box(e), w = box(why(e)), row = box(e.parentElement); \
        if (!near(b.left, row.left)) out.push(t + ' does not start at the edge of the card'); \
        if (w.top < b.bottom ? !near(middle(why(e)), middle(e)) || w.left - b.right < 6 : w.top - b.bottom < 6 || w.top - b.bottom > 14 || !near(w.left, b.left)) out.push('the reason of ' + t + ' is neither beside nor under it'); \
        if (phone && (b.height < 43.5 || !near(b.width, row.width))) out.push(t + ' is ' + Math.round(b.width) + ' x ' + Math.round(b.height) + ' px'); }); \
    const every = id('signout-everywhere'); \
    if (every) { const head = every.parentElement, about = head.querySelector('.dimmed'); if (!near(box(every).right, box(head).right)) out.push('Sign out everywhere is not at the right edge'); \
        if (phone && !near(middle(every), middle(head.querySelector('.card-title')), 3)) out.push('Sign out everywhere is not on the line of the title'); \
        if (box(about).height > parseFloat(getComputedStyle(about).fontSize) * 2) out.push('the description of the sessions wraps'); } \
    return out; })()";

/// The look and the picture of what is open now.
async fn picture(a: &Admin, dir: &std::path::Path, name: &str) -> Result<(), String> {
    let faults: Vec<String> = a.eval(LOOK).await?;
    if let Some(first) = faults.first() {
        return Err(format!("{name}: {first} ({} faults: {faults:?})", faults.len()));
    }
    a.screenshot(&dir.join(format!("{name}.png"))).await
}

/// The profile and the Sessions tab of the editor and the page of the invited person, at both widths.
async fn shoot(a: &Admin, editor: &str, invited: &str) -> Result<(), String> {
    let dir = crate::shots::review_dir(1193).await?;
    for (w, h) in [(1440u32, 900u32), (390, 844)] {
        kit::sized(a, w, h).await?;
        page(a, editor).await?;
        picture(a, &dir, &format!("sign-in-rights-profile-{w}")).await?;
        sessions(a).await?;
        a.eval::<bool>(&format!("(document.querySelector('{RESET}').scrollIntoView({{block: 'center'}}), true)")).await?;
        picture(a, &dir, &format!("sign-in-rights-sessions-{w}")).await?;
        page(a, invited).await?;
        picture(a, &dir, &format!("sign-in-rights-invite-{w}")).await?;
    }
    a.resize(1440, 900).await
}

/// Who may only see people has no menu on the page of the invited person, so the note does not name one.
async fn reader(base: &str, invited: &str) -> Result<(), String> {
    let a = kit::open_as(base, READER.email, crate::steps::auth::accounts::PASSWORD).await?;
    let result = async {
        page(&a, invited).await?;
        let menus = a.count("[data-testid=page-menu]").await;
        if menus != 0 {
            return Err(format!("{menus} menus on the page of a person"));
        }
        invited_note(&a, true).await
    }
    .await;
    a.close().await;
    result.map_err(|e| format!("as a reader: {e}"))
}

/// The manager's checks and pictures, then the admin's checks on the same pages.
async fn people(base: &str, editor: &str, invited: &str) -> Result<String, String> {
    let a = kit::open_as(base, MAKE.email, crate::steps::auth::accounts::PASSWORD).await?;
    let result = async {
        editor_page(&a, editor, true).await?;
        invited_page(&a, invited).await?;
        shoot(&a, editor, invited).await
    }
    .await;
    a.close().await;
    result?;
    reader(base, invited).await?;
    let a = kit::open_as(base, "admin@example.com", crate::password::demo()).await?;
    let result = async {
        editor_page(&a, editor, false).await.map_err(|e| format!("as the admin: {e}"))?;
        page(&a, invited).await?;
        invited_note(&a, false).await?;
        a.open_menu("[data-testid=page-menu]", &format!("[data-testid=page-menu-list] {RESEND}")).await?;
        expect(&a, RESEND, false, "").await.map_err(|e| format!("as the admin: {e}"))
    }
    .await;
    a.close().await;
    result?;
    Ok("a person who manages users finds the email address, the password, the two-factor reset and the invite of a person with a role they do not hold disabled with the reason, and the rest of the page open; the admin finds all of it open".into())
}

/// Seed, then check both people.
async fn run(t: &Target, base: &str, made: &Made) -> Result<String, String> {
    kit::seed(t, made, &MAKE).await?;
    kit::seed(t, made, &READER).await?;
    let invited = kit::invite(t, made, INVITED, "editor").await?;
    people(base, &kit::person(t, "editor@example.com").await?, &invited).await
}
