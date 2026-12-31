//! The admin offers only the roles a person may give (issue #1107). The closest step is `role-settings` (`access/role_settings.rs`), which
//! seeds a role and a person the same way but checks read-only pages; this one checks the role boxes of the new-person form and of the
//! Roles tab of a person who exists, so it is a file of its own.
//!
//! The admin makes a role "User manager" that may see roles and see, add and change users (not change roles), and a person who holds it.
//! That person finds the Administrator box disabled with the reason under it, the box of their own role open, and a role they do
//! not hold (Editor) disabled; a click on a disabled box changes nothing, on the form and on the Roles tab. On the Roles tab of an
//! administrator every box is disabled, also the one of the role they hold, with one reason (issue #1155). The admin finds no disabled
//! box on the new-person form. Pictures of the form and both tabs at 1440 and 390 px go to `shots/review-1155/`. The role and the person
//! are removed on every path (issue #729).
//!
//! What the pages of people do when the roles cannot be read is in `unread_roles.rs` (issue #1802).

use super::manager_kit::{self as kit, Made, Spec};
use super::unread_roles;
use crate::driver::Admin;
use crate::target::{Request, Target};
use headla::libs::core::demo::ADMINISTRATOR_ROLE_ID;

crate::steps::auto_step!("role-choices", 96, |c, r| {
    let (began, made) = (std::time::Instant::now(), Made::default());
    let work = run(c.target, c.base, &made);
    kit::finish("role-choices", r, (c.target, &made, began), work).await;
});

/// The person who manages users: see roles (the form lists them), see, add and change people; never change roles.
const MAKE: Spec = Spec {
    email: "role-choices-manager@example.com",
    role: "User manager",
    grants: &[("headla:roles", "select"), ("headla:users", "select"), ("headla:users", "insert"), ("headla:users", "update")],
};

/// The ids of what the demo project has: the role Editor, a person who holds it and an administrator.
struct Demo {
    editor: String,
    editor_user: String,
    admin_user: String,
}

/// The ids of the demo project, as the admin reads them.
async fn demo(t: &Target) -> Result<Demo, String> {
    let tok = kit::admin(t).await?;
    let find = |list: &crate::target::Response, key: &str, value: &str, id: &str| {
        list.data().as_array().into_iter().flatten().find(|x| x[key].as_str() == Some(value)).and_then(|x| x[id].as_str().map(String::from))
    };
    let roles = t.call(Request::new("GET", "/roles").token(Some(&tok))).await;
    let users = t.call(Request::new("GET", "/users").token(Some(&tok))).await;
    let person = |email: &str| find(&users, "email", email, "id").ok_or_else(|| format!("{email} is not in the list"));
    Ok(Demo {
        editor: find(&roles, "key", "editor", "id").ok_or("the role Editor is not in the list")?,
        editor_user: person("editor@example.com")?,
        admin_user: person("admin@example.com")?,
    })
}

/// Per role box of the form: its test id, whether it is disabled, ticked, and the text that `aria-describedby` points at.
const BOXES: &str = "[...document.querySelectorAll('[data-testid=user-roles] [role=checkbox]')].map(b => ({ id: b.dataset.testid.replace('user-role-', ''), \
    disabled: b.disabled, ticked: b.getAttribute('aria-checked') === 'true', \
    why: (document.getElementById(b.getAttribute('aria-describedby') || '-')?.innerText || '').trim() }))";

#[derive(serde::Deserialize)]
struct RoleBox {
    id: String,
    disabled: bool,
    ticked: bool,
    why: String,
}

/// The boxes of the open form; the roles are drawn once the page has read them.
async fn boxes(a: &Admin) -> Result<Vec<RoleBox>, String> {
    a.wait("[data-testid=user-roles] [role=checkbox]").await?;
    a.settled().await?;
    a.eval(BOXES).await
}

/// The person who manages users: Administrator and Editor are disabled with their reason, which speaks of giving a role and of taking it
/// away, and their own role is open.
fn manager_boxes(list: &[RoleBox], own: &str, editor: &str, at: &str) -> Result<(), String> {
    let get = |id: &str| list.iter().find(|b| b.id == id).ok_or_else(|| format!("{at}: no box for the role {id}"));
    let (admin, editor, own) = (get(ADMINISTRATOR_ROLE_ID)?, get(editor)?, get(own)?);
    if !admin.disabled || admin.why != "Only an administrator can give the Administrator role or take it away." {
        return Err(format!("{at}: the Administrator box is disabled: {}, with the reason {:?}", admin.disabled, admin.why));
    }
    if !editor.disabled || editor.why != "You can only give or take away roles you hold yourself, unless you may change roles." {
        return Err(format!("{at}: the Editor box is disabled: {}, with the reason {:?}", editor.disabled, editor.why));
    }
    if own.disabled || !own.why.is_empty() {
        return Err(format!("{at}: the box of the role they hold is disabled ({}) or has a reason ({:?})", own.disabled, own.why));
    }
    Ok(())
}

/// The Roles tab of an administrator: every box is disabled, all for the one reason, which is written once.
fn administrator_boxes(list: &[RoleBox], own: &str, lines: usize) -> Result<(), String> {
    const WHY: &str = "Only an administrator can change the roles of an administrator.";
    if let Some(b) = list.iter().find(|b| !b.disabled || b.why != WHY) {
        return Err(format!("the page of an administrator: the box {} is disabled: {}, with the reason {:?}", b.id, b.disabled, b.why));
    }
    let ticked = |id: &str| list.iter().any(|b| b.id == id && b.ticked);
    if !ticked(ADMINISTRATOR_ROLE_ID) || !list.iter().any(|b| b.id == own) || lines != 1 {
        return Err(format!("the page of an administrator: Administrator is ticked: {}, {} boxes, {lines} reasons", ticked(ADMINISTRATOR_ROLE_ID), list.len()));
    }
    Ok(())
}

/// A click on the disabled box of each of `roles` leaves every box as it was, ticked or not.
async fn clicks_are_refused(a: &Admin, roles: &[&str]) -> Result<(), String> {
    let state = |list: Vec<RoleBox>| list.into_iter().map(|b| (b.id, b.ticked)).collect::<Vec<_>>();
    let before = state(boxes(a).await?);
    for role in roles {
        a.eval::<bool>(&format!("(document.querySelector('[data-testid=user-role-{role}]').click(), true)")).await?;
        if state(boxes(a).await?) != before {
            return Err(format!("a click on the disabled box of {role} changed the ticked roles"));
        }
    }
    Ok(())
}

/// Open the Roles tab of the person `user` and read its boxes.
async fn roles_tab(a: &Admin, user: &str) -> Result<Vec<RoleBox>, String> {
    a.goto(&format!("/admin/users/{user}")).await?;
    a.wait("[data-testid=tab-roles]").await?;
    a.click("[data-testid=tab-roles]").await?;
    boxes(a).await
}

/// The picture of the form at 1440 and 390 px, the boxes and their reasons in view, and the measured look: each reason stands
/// right under the boxes it explains, its lock at the left edge of the label above and its words under the words of the box, and is
/// written once; no text is cut off, the tick of a disabled box can be seen (7:1), and a disabled box is told from an open one by its
/// dimmed words (still 5.5:1, 7:1 when ticked) and its fill. On a phone the boxes of a set are one list with even steps. A field scrolled
/// to stops below the head, which covers the card to its edges; its title keeps 12 px to the top bar and its Cancel starts where the card does.
async fn shoot(a: &Admin, dir: &std::path::Path, name: &str) -> Result<(), String> {
    const LOOK: &str = "(() => { const out = [], g = document.querySelector('[data-testid=user-roles]'), l = document.querySelector('#user-roles-label').getBoundingClientRect(); \
        [...document.querySelectorAll('[data-testid^=user-role-reason-]')].forEach(e => { const r = e.getBoundingClientRect(), words = e.querySelector('span').getBoundingClientRect(), set = e.closest('.role-set'); \
          const own = set ? [...set.querySelectorAll('[role=checkbox]')] : [], next = set?.nextElementSibling, end = Math.max(...own.map(b => b.getBoundingClientRect().bottom)); \
          if (!own.length || own.some(b => b.getAttribute('aria-describedby') !== e.id)) { out.push('a reason does not stand with the boxes it explains'); return; } \
          if (r.top < end || r.top - end > 8) out.push('a reason is ' + Math.round(r.top - end) + ' px under its boxes'); \
          if (Math.abs(r.left - l.left) > 1) out.push('a reason starts ' + Math.round(r.left - l.left) + ' px from the left edge of the label'); \
          if (Math.abs(words.left - own[0].querySelector('.cb-label').getBoundingClientRect().left) > 1) out.push('the words of a reason do not start under the words of its box'); \
          if (next && next.getBoundingClientRect().top - r.bottom < 12) out.push('a reason has no room to the next boxes'); \
          if (e.scrollWidth > e.clientWidth + 1) out.push('a reason is cut off'); }); \
        const said = [...document.querySelectorAll('[data-testid^=user-role-reason-]')].map(e => e.innerText); if (new Set(said).size < said.length) out.push('a reason is written twice'); \
        const all = [...g.querySelectorAll('[role=checkbox]')], at = all.map(b => b.getBoundingClientRect()); \
        if (innerWidth <= 600) at.forEach((r, i) => { if (r.height < 44) out.push('a role box is ' + Math.round(r.height) + ' px high'); \
          if (Math.abs(r.left - at[0].left) > 1) out.push('the role boxes are not one list'); else if (i && r.top - at[i - 1].bottom > 4 && all[i].parentElement === all[i - 1].parentElement) out.push('two role boxes are ' + Math.round(r.top - at[i - 1].bottom) + ' px apart'); }); \
        const main = document.querySelector('.main'), head = document.querySelector('[data-testid=action-bar]'), bar = head.getBoundingClientRect(), kept = parseFloat(getComputedStyle(main).scrollPaddingTop); \
        if (bar.height > kept) out.push('the head is ' + Math.round(bar.height) + ' px high and the page keeps ' + kept + ' px for it, so a field scrolled to is under it'); \
        if (!getComputedStyle(head).boxShadow.includes('4px 0px')) out.push('the shadow of the card shows beside the head'); \
        const first = [...head.querySelectorAll('.btn:not(.icon-btn)')][0].getBoundingClientRect(); \
        if (innerWidth <= 600 && Math.abs(first.left - document.querySelector('.form-card').getBoundingClientRect().left) > 1) out.push('Cancel does not start at the edge of the card'); \
        const tile = head.querySelector('.coll-tile').getBoundingClientRect(); if (innerWidth <= 600 && tile.top - bar.top < 12) out.push('the title touches the top bar: ' + Math.round(tile.top - bar.top) + ' px'); \
        const lum = c => c.match(/[\\d.]+/g).slice(0, 3).map(v => { const x = v / 255; return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }).reduce((sum, x, i) => sum + x * [0.2126, 0.7152, 0.0722][i], 0); \
        const apart = (c, d) => { const [x, y] = [lum(c), lum(d)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); }; \
        [...g.querySelectorAll('[role=checkbox]:disabled')].forEach(b => { const words = apart(getComputedStyle(b.querySelector('.cb-label')).color, 'rgb(255, 255, 255)'), fill = apart(getComputedStyle(b.querySelector('.cb-box')).backgroundColor, 'rgb(255, 255, 255)'); \
          const ticked = b.getAttribute('aria-checked') === 'true'; \
          if (words < (ticked ? 7 : 5.5) || words > (ticked ? 12 : 7) || fill < 1.3) out.push('a disabled box looks like an open one or cannot be read: words ' + words.toFixed(1) + ':1, fill ' + fill.toFixed(1) + ':1'); }); \
        [...g.querySelectorAll('[aria-checked=true] .cb-box')].forEach(b => { const s = getComputedStyle(b), ratio = apart(s.color, s.backgroundColor); \
          if (ratio < (b.closest('button').disabled ? 7 : 4.5)) out.push('the tick of a role has a contrast of ' + ratio.toFixed(1) + ':1'); }); \
        return out; })()";
    // The roles in view, and no field cut in half by the head in the picture.
    const IN_VIEW: &str = "(() => { document.querySelector('[data-testid=user-roles]').scrollIntoView({ block: 'center' }); \
        const main = document.querySelector('.main'), end = document.querySelector('[data-testid=action-bar]').getBoundingClientRect().bottom; \
        const cut = [...document.querySelectorAll('.form-card .field')].map(e => e.getBoundingClientRect()).find(r => r.top < end && r.bottom > end); \
        if (cut) main.scrollBy(0, cut.top - end - 12); return true; })()";
    for (w, h) in [(1440u32, 900u32), (390, 844)] {
        kit::sized(a, w, h).await?;
        a.eval::<bool>(IN_VIEW).await?;
        let faults: Vec<String> = a.eval(LOOK).await?;
        if let Some(first) = faults.first() {
            return Err(format!("{name} at {w} px: {first} ({} faults)", faults.len()));
        }
        let file = format!("{name}-{w}x{h}.png");
        a.screenshot(&dir.join(file)).await?;
    }
    a.resize(1440, 900).await
}

/// The manager's checks on the new-person form and on the Roles tab of an editor and of an administrator, then the admin's.
async fn people(base: &str, own: &str, manager: &str, demo: &Demo) -> Result<String, String> {
    let dir = crate::shots::review_dir(1155).await?;
    let a = kit::open_as(base, MAKE.email, crate::steps::auth::accounts::PASSWORD).await?;
    let result = async {
        a.goto("/admin/users/new").await?;
        manager_boxes(&boxes(&a).await?, own, &demo.editor, "the new-person form")?;
        clicks_are_refused(&a, &[ADMINISTRATOR_ROLE_ID, &demo.editor]).await?;
        shoot(&a, &dir, "role-choices-new").await?;
        manager_boxes(&roles_tab(&a, &demo.editor_user).await?, own, &demo.editor, "the Roles tab")?;
        clicks_are_refused(&a, &[ADMINISTRATOR_ROLE_ID, &demo.editor]).await?;
        shoot(&a, &dir, "role-choices-roles-tab").await?;
        let list = roles_tab(&a, &demo.admin_user).await?;
        administrator_boxes(&list, own, a.count("[data-testid^=user-role-reason-]").await)?;
        clicks_are_refused(&a, &[own, ADMINISTRATOR_ROLE_ID]).await?;
        shoot(&a, &dir, "role-choices-administrator").await
    }
    .await;
    a.close().await;
    result?;
    let a = kit::open_as(base, "admin@example.com", crate::password::demo()).await?;
    let result = async {
        a.goto("/admin/users/new").await?;
        let shut = boxes(&a).await?.iter().filter(|b| b.disabled || !b.why.is_empty() || b.ticked).count();
        if shut != 0 {
            return Err(format!("the admin finds {shut} role boxes disabled or ticked on the new-person form"));
        }
        unread_roles::told_and_kept(&a, manager).await
    }
    .await;
    a.close().await;
    result?;
    Ok("a person who manages users finds the Administrator box and a role they do not hold disabled with their reasons, the box of their own role open, and a click on a disabled box changes nothing, on the new-person form and on the Roles tab; on the Roles tab of an administrator every box is disabled with one reason; the admin finds every box open; when the roles cannot be read, each page of people keeps its heading and says so, nobody can be selected or stays selected, no form opens, one that is open keeps what was typed, and Try again brings the roles back".into())
}

/// Seed, then check both people.
async fn run(t: &Target, base: &str, made: &Made) -> Result<String, String> {
    let own = kit::seed(t, made, &MAKE).await?;
    people(base, &own, &kit::person(t, MAKE.email).await?, &demo(t).await?).await
}
