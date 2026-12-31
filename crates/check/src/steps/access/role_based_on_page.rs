//! "Based on" on the Details tab of a role and the inherited cells of its Access table (issue #1367): the select offers neither the
//! role itself, the built-in roles nor the Administrator role; a base is set and saved; the table shows the cells that come only from
//! the base with "from <base>", and the menu of the cell opens the base; an own deny stays Blocked; a loop is refused with the server's
//! reason under the field; clearing the base takes the inherited cells away. Pictures, light and dark, at 1440, 390 and 360 px go to `shots/review-1367/`.
//!
//! The closest step is `role-admin-switch` (`role_admin_switch.rs`), which saves another field of the same tab; it cannot be extended:
//! it is about "May use the admin" and has a second browser for a member's sign-in, which this step does not need.

use super::role_based_on_levels::own_levels;
use crate::driver::Admin;
use crate::steps::ui::faults::measured;
use crate::target::{Request, Target};
use headla::libs::core::demo::AUTHOR_ROLE_ID;
use serde_json::{json, Value};
use std::path::Path;

crate::steps::auto_step!("role-based-on-page", 287, |c, r| {
    if c.admin.is_some() {
        let said = in_browser(c.base, c.target).await;
        r.record("role-based-on-page", said.is_ok(), said.unwrap_or_else(|e| e));
    }
});

const SIZES: [(u32, u32); 3] = [(1440, 900), (390, 844), (360, 800)];
const SELECT: &str = "[data-testid=role-based-on]";

/// What a step's body gives back while its browser is open.
pub(super) type Body<'a> = std::pin::Pin<Box<dyn std::future::Future<Output = Result<String, String>> + 'a>>;

/// Run `body` in a browser of its own: it resizes the window, and the steps that share the main browser must find it as they left it.
/// A failure says the page the browser stood on. Shared with `role_policies_page.rs`.
pub(super) async fn in_browser_of(base: &str, t: &Target, body: for<'a> fn(&'a Admin, &'a Target) -> Body<'a>) -> Result<String, String> {
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    let result = body(&a, t).await;
    let page = a.path().await;
    a.close().await;
    result.map_err(|e| format!("{e} (page {page:?})"))
}

async fn in_browser(base: &str, t: &Target) -> Result<String, String> {
    in_browser_of(base, t, |a, t| Box::pin(run(a, t))).await
}

async fn make(t: &Target, token: &str, name: &str) -> Result<String, String> {
    let made = t.call(Request::new("POST", "/roles").token(Some(token)).body(json!({"name": name}))).await;
    made.data()["id"].as_str().map(String::from).ok_or_else(|| format!("no role {name}: {}", made.text))
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let (staff, lead) = (make(t, &token, "Staff 1367").await?, make(t, &token, "Lead 1367").await);
    let result = match &lead {
        Ok(lead) => proofs(a, t, &token, &staff, lead).await,
        Err(e) => Err(e.clone()),
    };
    // Staff is based on Lead: it goes first.
    for id in std::iter::once(&staff).chain(lead.iter()) {
        let _ = t.call(Request::new("DELETE", &format!("/roles/{id}")).token(Some(&token))).await;
    }
    result
}

async fn proofs(a: &Admin, t: &Target, token: &str, staff: &str, lead: &str) -> Result<String, String> {
    a.goto("/admin/").await?;
    a.sign_in("admin@example.com", crate::password::demo()).await?;
    let dir = crate::shots::review_dir(1367).await?;
    let (row, author) = author_read(t, token).await?;
    let options = open_details(a, staff).await?;
    let help_none = help(a).await?;
    a.choose(SELECT, AUTHOR_ID).await?;
    let help_set = help(a).await?;
    if !help_set.starts_with("Members also get everything ") || !help_set.ends_with("What is Blocked there stays blocked.") || help_none == help_set {
        return Err(format!("the line under the field reads {help_set:?} (without a base {help_none:?})"));
    }
    shoot(a, &dir, "role-based-on-details").await?;
    save(a).await?;
    let based = based_on(t, token, staff).await?;
    if based != json!(AUTHOR_ID) {
        return Err(format!("the saved base is {based}"));
    }
    let inherited = inherited_cell(a, staff, &row, &author, &dir).await?;
    let own = own_deny(a, t, token, staff, &row, &dir).await?;
    let levels = own_levels(a, t, token, (staff, lead, &row)).await?;
    let refused = loop_refused(a, t, token, staff, lead).await?;
    clear(a, t, token, staff, &row).await?;
    Ok(format!("{options}; {inherited}; {own}; {levels}; {refused}; clearing the base took the inherited cells away; pictures, light and dark, at 1440, 390 and 360 px"))
}

const AUTHOR_ID: &str = AUTHOR_ROLE_ID;

/// A collection the author role may read, and the name of the author role.
async fn author_read(t: &Target, token: &str) -> Result<(String, String), String> {
    let grants = t.call(Request::new("GET", "/permissions").token(Some(token))).await;
    let limits = t.call(Request::new("GET", "/policies").token(Some(token))).await;
    // A read with no field list and no row policy is All; any other would be Some.
    let limited = |c: &Value| limits.data().as_array().into_iter().flatten().any(|p| p["role"] == AUTHOR_ID && p["privilege"] == "select" && p["collection"] == *c);
    let row = grants.data().as_array().into_iter().flatten()
        .find(|g| g["role"] == AUTHOR_ID && g["privilege"] == "select" && g["effect"] == "allow" && g["columns"].is_null() && !limited(&g["collection"]))
        .and_then(|g| g["collection"].as_str().map(String::from))
        .ok_or("the author role has no plain read grant")?;
    let role = t.call(Request::new("GET", &format!("/roles/{AUTHOR_ID}")).token(Some(token))).await;
    let name = role.data()["name"].as_str().map(String::from).ok_or("the author role has no name")?;
    Ok((row, name))
}

/// Open the Details tab and read the options of the select: not the role, the built-in roles or the Administrator role.
async fn open_details(a: &Admin, role: &str) -> Result<String, String> {
    a.goto(&format!("/admin/roles/{role}")).await?;
    a.wait("[data-testid=role-page]").await?;
    a.click("[data-testid=tab-details]").await?;
    a.wait(SELECT).await?;
    a.settled().await?;
    a.click(SELECT).await?;
    a.wait(".popover [role=option]").await?;
    let values: Vec<String> = a.eval("[...document.querySelectorAll('.popover [role=option]')].map(o => o.dataset.value)").await?;
    // Close the list with the key a person uses; `choose` opens it again.
    a.click(SELECT).await?;
    a.wait_until("the list to close", "!document.querySelector('.popover [role=listbox]')").await?;
    let bad = [role, ANON, AUTHENTICATED, ADMIN];
    if values.iter().any(|v| bad.contains(&v.as_str())) || !values.iter().any(|v| v == AUTHOR_ID) {
        return Err(format!("the select offers {values:?}"));
    }
    Ok(format!("the select offers {} roles, not the role itself, the built-in roles or the Administrator role", values.len()))
}

const ANON: &str = headla::libs::core::access::ANON_ROLE;
const AUTHENTICATED: &str = headla::libs::core::access::AUTHENTICATED_ROLE;
const ADMIN: &str = headla::libs::core::demo::ADMINISTRATOR_ROLE_ID;

async fn help(a: &Admin) -> Result<String, String> {
    a.eval(&format!("document.querySelector({SELECT:?}).closest('.field').querySelector('.description').innerText.trim()")).await
}

async fn save(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=role-details-save]").await?;
    a.wait_toast("Role saved").await
}

async fn based_on(t: &Target, token: &str, role: &str) -> Result<Value, String> {
    let got = t.call(Request::new("GET", &format!("/roles/{role}")).token(Some(token))).await;
    Ok(got.data()["based_on"].clone())
}

/// The Permissions tab of the role.
pub(super) async fn open_table(a: &Admin, role: &str) -> Result<(), String> {
    a.goto(&format!("/admin/roles/{role}")).await?;
    a.wait("[data-testid=permissions-table]").await?;
    a.settled().await
}

/// A note that is cut with an ellipsis stands whole in the tooltip of its button and in the name a screen reader says (issue #1471, second
/// review); gives what is wrong.
pub(super) const CUT_NOTES: &str = "(() => [...document.querySelectorAll('[data-inherited] .level-btn')].flatMap(b => { const n = b.querySelector('.level-note'); \
    if (n.scrollWidth <= n.clientWidth) return []; if (innerWidth < 760) return [`${n.innerText} is cut off on a phone`]; \
    return [['tooltip', b.title], ['name', b.getAttribute('aria-label') || '']].filter(([, said]) => !said.includes(n.textContent)).map(([what]) => `${n.textContent} is cut off and its ${what} does not say it`); }))()";

/// The level and the note of each inherited cell are inside its button. On a phone a long name of a base wraps and is read whole; in the
/// table it is one line, whole in the tooltip when it is cut, and no button is taller for it (issue #1471). The buttons side by side are
/// of one height.
pub(super) const CELL_LOOK: &str = "(() => { const out = []; const rows = {}; \
    document.querySelectorAll('[data-inherited] .level-btn').forEach(b => { \
    const t = b.querySelector('.level-text').getBoundingClientRect(), r = b.getBoundingClientRect(); \
    const n = b.querySelector('.level-note'); const wide = innerWidth >= 760; \
    if ((wide || n.innerText.length < 20) && r.height > 45) out.push(`${b.innerText} is ${r.height} px high`); \
    if (t.left < r.left - 1 || t.right > r.right + 1 || t.top < r.top - 1 || t.bottom > r.bottom + 1) out.push(`${b.innerText} does not fit its button`); }); \
    document.querySelectorAll('.access-table .level-btn').forEach(b => { const r = b.getBoundingClientRect(); \
    const k = `${b.closest('tr').dataset.testid} ${Math.round(r.bottom)}`; (rows[k] ||= new Set()).add(Math.round(r.height)); \
    if (r.height < 43.5) out.push(`${b.innerText} is ${r.height} px high`); }); \
    for (const [k, hs] of Object.entries(rows)) if (hs.size > 1) out.push(`${k}: the buttons are ${[...hs].join(' and ')} px high`); \
    if (!document.querySelector('[data-inherited]')) out.push('no inherited cell'); return out; })()";

/// The cell of `row` comes from the author role, says so, and its menu opens the author role.
async fn inherited_cell(a: &Admin, staff: &str, row: &str, author: &str, dir: &Path) -> Result<String, String> {
    open_table(a, staff).await?;
    let cell = format!("[data-testid=level-{row}-select]");
    let [level, from]: [String; 2] = a.eval(&format!("(() => {{ const c = document.querySelector({cell:?}); return [c?.dataset.level || '', c?.dataset.inherited || '']; }})()")).await?;
    let said = a.text(&format!("{cell} .level-btn")).await?;
    if level != "all" || from != AUTHOR_ID || !said.contains(&format!("from {author}")) {
        return Err(format!("the inherited cell of {row} is {level:?} from {from:?}, reads {said:?}"));
    }
    shoot_table(a, dir, "role-based-on-table", CELL_LOOK).await?;
    let menu = a.pick_from_menu(&format!("[data-testid=grant-{row}-select]"), &format!("[data-testid=level-{row}-select-open-{AUTHOR_ID}]")).await?;
    a.wait_until("the author role", &format!("location.pathname.endsWith('/{AUTHOR_ID}')")).await?;
    Ok(format!("the read cell of {row} says All, from {author}, and its menu opens that role{menu}"))
}

/// An own deny of the role shows Blocked, not the base's level.
async fn own_deny(a: &Admin, t: &Target, token: &str, staff: &str, row: &str, dir: &Path) -> Result<String, String> {
    let body = json!({"role": staff, "collection": row, "privilege": "select", "effect": "deny"});
    let made = t.call(Request::new("POST", "/permissions").token(Some(token)).body(body)).await;
    if made.status >= 300 {
        return Err(format!("the deny: {} {}", made.status, made.text));
    }
    open_table(a, staff).await?;
    let [level, from]: [String; 2] = a.eval(&format!("(() => {{ const c = document.querySelector('[data-testid=level-{row}-select]'); return [c.dataset.level, c.dataset.inherited || '']; }})()")).await?;
    shoot_table(a, dir, "role-based-on-own-deny", "[]").await?;
    let gone = t.call(Request::new("DELETE", &format!("/permissions/{}", made.data()["id"])).token(Some(token))).await;
    if level != "blocked" || !from.is_empty() || gone.status >= 300 {
        return Err(format!("with its own deny the cell is {level:?} from {from:?}"));
    }
    Ok("an own deny stays Blocked over the base's allow".into())
}

/// Lead is offered the staff role as a base, and the server's reason for refusing the loop stands under the field.
async fn loop_refused(a: &Admin, t: &Target, token: &str, staff: &str, lead: &str) -> Result<String, String> {
    let set = t.call(Request::new("PATCH", &format!("/roles/{staff}")).token(Some(token)).body(json!({"based_on": lead}))).await;
    if set.status != 200 {
        return Err(format!("staff on lead: {} {}", set.status, set.text));
    }
    open_details(a, lead).await?;
    a.choose(SELECT, staff).await?;
    a.click("[data-testid=role-details-save]").await?;
    a.wait("[data-testid=role-based-on-error]").await?;
    let said = a.text("[data-testid=role-based-on-error]").await?;
    if !said.contains("loop") {
        return Err(format!("the refusal reads {said:?}"));
    }
    Ok("a loop is refused with the reason under the field".into())
}

/// Clear the base with the select's clear button: the API drops it and the inherited cell is gone.
async fn clear(a: &Admin, t: &Target, token: &str, staff: &str, row: &str) -> Result<(), String> {
    // `loop_refused` left staff on the empty Lead role: put it back on the author role and see the inherited cells first, so the
    // check below can fail.
    let set = t.call(Request::new("PATCH", &format!("/roles/{staff}")).token(Some(token)).body(json!({"based_on": AUTHOR_ID}))).await;
    open_table(a, staff).await?;
    let before = a.count("[data-inherited]").await;
    if set.status != 200 || before == 0 {
        return Err(format!("staff on the author role: {} and {before} inherited cells before clearing", set.status));
    }
    open_details(a, staff).await?;
    a.click("[data-testid=role-based-on-clear]").await?;
    save(a).await?;
    let based = based_on(t, token, staff).await?;
    open_table(a, staff).await?;
    let inherited = a.count("[data-inherited]").await;
    if !based.is_null() || inherited > 0 {
        return Err(format!("after clearing, the base is {based} and {inherited} cells are inherited ({row})"));
    }
    Ok(())
}

const DETAILS_LOOK: &str = "(() => { const out = []; const s = document.querySelector('[data-testid=role-based-on]'); const box = document.querySelector('[data-testid=role-name-input]'); \
    if (Math.abs(s.getBoundingClientRect().left - box.getBoundingClientRect().left) > 1) out.push('the select does not start at the edge of the boxes'); \
    const help = s.closest('.field').querySelector('.description'); if (help.scrollWidth > help.clientWidth + 1) out.push('the line under the field is cut off'); return out; })()";

async fn shoot(a: &Admin, dir: &Path, name: &str) -> Result<(), String> {
    both_schemes(a, dir, name, DETAILS_LOOK).await
}

async fn shoot_table(a: &Admin, dir: &Path, name: &str, look: &str) -> Result<(), String> {
    both_schemes(a, dir, name, look).await
}

/// The same measured pictures in light and then in dark; the browser is put back to light and 1440 px for the next step.
async fn both_schemes(a: &Admin, dir: &Path, name: &str, look: &str) -> Result<(), String> {
    measured::light_shots_at(a, dir, name, look, &SIZES).await?;
    measured::dark_shots_at(a, dir, name, look, &SIZES).await?;
    a.set_media(false, true).await?;
    a.resize(1440, 900).await
}
