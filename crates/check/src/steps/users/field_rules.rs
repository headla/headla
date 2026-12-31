//! Which fields of people a role may write (issue #1141). The closest step is `role-choices` (`users/role_choices.rs`), which seeds a role
//! and a person the same way but opens no Access table; `roles-page` (`access/roles_page.rs`) limits a collection, whose panel asks about
//! items, too. This one limits a system area and then works as the person who holds the limited role, so it is a file of its own.
//!
//! The admin opens the role "Field help desk": Users offers Some for See (issue #1142), Add and Edit and not for Delete. The panel of Edit asks only
//! which fields, names them in words, and Done saves the grant with the names and the status. The panel of Project settings names every
//! setting in words. The person who holds the role then changes the last name and the status of somebody on their page, while the
//! admin gives that person a first name: the form shows it after the save, and a second save leaves it alone (issue #1257). A new email
//! address is refused by its name. Issue #1249: the same person finds what the list does not reach locked, see `field_rules_closed.rs`. Pictures of both panels at 1440 and 390 px go to `shots/review-1141/`, those of the page of the person after the save to `shots/review-1257/`. The role and the people are removed
//! on every path.

use super::field_rules_closed as closed;
use super::manager_kit::{self as kit, Made, Spec};
use crate::clean::{self, Names};
use crate::driver::Admin;
use crate::steps::auth::accounts::{make_user, PASSWORD};
use crate::target::{Request, Target};
use serde_json::{json, Value};
use std::time::Duration;

crate::steps::auto_step!("people-fields", 98, |c, r| {
    let (began, made) = (std::time::Instant::now(), Made::default());
    let clean = async {
        let (kit, helped) = (kit::clean(c.target, &made).await, remove_helped(c.target).await);
        kit.and(helped)
    };
    let done = crate::wait::then_clean(Duration::from_secs(300), run(c.target, c.base, &made), clean).await;
    let (passed, said) = done.map_or_else(|e| (false, e), |d| (true, d));
    r.record_timed("people-fields", passed, said, began.elapsed());
});

/// The person who helps people: see roles (the form lists them), see and change people. The step limits the change in the Access table.
const MAKE: Spec = Spec {
    email: "people-fields-desk@example.com",
    role: "Field help desk",
    grants: &[("headla:roles", "select"), ("headla:users", "select"), ("headla:users", "update"), ("headla:settings", "select")],
};

/// The person who is helped.
const HELPED: &str = "people-fields-helped@example.com";

async fn remove_helped(t: &Target) -> Result<(), String> {
    clean::leftovers(t, &kit::admin(t).await?, Names { users: &[HELPED], ..Names::NONE }).await
}

/// The levels the open menu of a cell offers, by the last word of their test ids.
const OFFERED: &str = "[...document.querySelectorAll('.popover [role=menuitem]')].map(b => b.dataset.testid.split('-').pop())";

/// The levels the cell of `privilege` on people offers, then the menu shut again.
async fn offered(a: &Admin, privilege: &str) -> Result<Vec<String>, String> {
    let list = format!("[data-testid=\"level-headla:users-{privilege}-list\"]");
    a.open_menu(&format!("[data-testid=\"grant-headla:users-{privilege}\"]"), &list).await?;
    let levels = a.eval(OFFERED).await?;
    a.press("Escape").await?;
    a.wait_until("the menu to close", "!document.querySelector('.popover [role=menuitem]')").await?;
    Ok(levels)
}

/// Open the side panel of a cell of a system area and tick "some fields".
async fn open_fields(a: &Admin, cell: &str) -> Result<(), String> {
    a.pick_from_menu(&format!("[data-testid=\"grant-{cell}\"]"), &format!("[data-testid=\"level-{cell}-some\"]")).await?;
    a.wait("[data-testid=access-panel]").await?;
    a.click("[data-testid=panel-fields-some]").await?;
    a.wait("[data-testid=panel-field-list] [role=checkbox]").await?;
    a.settled().await
}

/// What the open panel shows: its title and sentence, whether it asks about items, the words of the boxes, and what looks wrong.
const PANEL: &str = "(() => { const p = document.querySelector('[data-testid=access-panel]'); const faults = []; \
    const boxes = [...p.querySelectorAll('[data-testid=panel-field-list] [role=checkbox]')]; \
    const lefts = [...new Set(boxes.map(b => Math.round(b.getBoundingClientRect().left)))]; \
    if (lefts.length > 2) faults.push('the boxes start at ' + lefts.join(', ') + ' px'); \
    for (const b of boxes) { const r = b.getBoundingClientRect(); \
      if (b.scrollWidth > b.clientWidth + 1) faults.push(b.innerText + ' is cut off'); \
      if (innerWidth <= 600 && r.height < 43.5) faults.push(b.innerText + ' is ' + Math.round(r.height) + ' px high'); } \
    if (p.scrollWidth > p.clientWidth + 1) faults.push('the panel scrolls sideways'); \
    return { text: p.innerText, summary: p.querySelector('[data-testid=panel-summary]').innerText, \
      items: p.querySelectorAll('[data-testid=panel-items], [data-testid=panel-save-scope]').length, \
      labels: boxes.map(b => (b.getAttribute('aria-label') || b.innerText).trim()), faults }; })()";

#[derive(serde::Deserialize)]
struct Panel {
    text: String,
    summary: String,
    items: usize,
    labels: Vec<String>,
    faults: Vec<String>,
}

/// The open panel of an area: no question about items, `count` boxes in words, nothing that looks wrong at 1440 and 390 px; a picture of each.
async fn look(a: &Admin, name: &str, count: usize) -> Result<Panel, String> {
    let dir = crate::shots::review_dir(1141).await?;
    let mut last = None;
    for (w, h) in [(390u32, 844u32), (1440, 900)] {
        kit::sized(a, w, h).await?;
        let p: Panel = a.eval(PANEL).await?;
        a.screenshot(&dir.join(format!("{name}-{w}x{h}.png"))).await?;
        let keys = p.labels.iter().any(|l| l.is_empty() || l.contains('_') || l.contains("access-field"));
        if p.items != 0 || p.labels.len() != count || keys || p.text.contains('_') || !p.faults.is_empty() {
            return Err(format!("{name} at {w} px: {} questions about items, the boxes {:?}, faults {:?}, the text {:?}", p.items, p.labels, p.faults, p.text));
        }
        last = Some(p);
    }
    last.ok_or_else(|| "no width was looked at".to_string())
}

/// The admin limits the change of people to the names and the status, and reads the panel of the settings.
async fn limit(a: &Admin, role: &str) -> Result<(), String> {
    a.goto(&format!("/admin/roles/{role}")).await?;
    a.wait("[data-testid=permissions-table]").await?;
    a.settled().await?;
    for (privilege, some) in [("select", true), ("insert", true), ("update", true), ("delete", false)] {
        let levels = offered(a, privilege).await?;
        if levels.iter().any(|l| l == "some") != some || levels.len() != if some { 4 } else { 3 } {
            return Err(format!("{privilege} on Users offers {levels:?}"));
        }
    }
    open_fields(a, "headla:settings-update").await?;
    look(a, "settings-fields", 20).await?;
    // Every setting but the default language (issue #1249).
    a.click("[data-testid=panel-field-default_language]").await?;
    a.click("[data-testid=panel-save]").await?;
    a.wait("[data-testid=\"level-headla:settings-update\"][data-level=some]").await?;
    a.wait_until("the message to go", "!document.querySelector('[data-testid=toast]')").await?;
    open_fields(a, "headla:users-update").await?;
    // The password stays in the list: the page of the person at 390 px then has its show button to look at (review of issue #1257).
    for field in ["email", "roles"] {
        a.click(&format!("[data-testid=panel-field-{field}]")).await?;
    }
    let p = look(a, "people-fields", 6).await?;
    let want = "can edit all users, only the fields First name, Last name, Status, Password.";
    if !p.summary.contains(want) || !p.text.contains(": edit users") {
        return Err(format!("the panel says {:?}", p.text));
    }
    let found: Vec<String> = a.axe().await?.iter().map(|v| v.describe()).collect();
    if !found.is_empty() {
        return Err(format!("axe-core with the panel open: {}", found.join(" | ")));
    }
    a.click("[data-testid=panel-save]").await?;
    a.wait_toast("Access saved").await?;
    a.wait("[data-testid=\"level-headla:users-update\"][data-level=some]").await
}

/// The grant the API holds is the list that was ticked.
async fn stored(t: &Target, role: &str) -> Result<(), String> {
    let all = t.call(Request::new("GET", "/permissions").token(Some(&kit::admin(t).await?))).await;
    let of = |g: &&Value| g["role"] == role && g["collection"] == "headla:users" && g["privilege"] == "update";
    let columns = all.data().as_array().into_iter().flatten().find(of).map(|g| g["columns"].clone());
    if columns != Some(json!(["first_name", "last_name", "status", "password"])) {
        return Err(format!("the stored list is {columns:?}"));
    }
    Ok(())
}

/// The first name the admin gives the person while the page of that person is open.
const GIVEN: &str = "Given";

/// What looks wrong on the page of a person on a phone, right after a save: the message lies over the page, the show button of the password is not
/// drawn inside its box, the address under the name is broken, or the buttons of the header are not one row from edge to edge.
const PHONE: &str = r#"(() => {
  const out = [], q = s => document.querySelector(s), r = e => e.getBoundingClientRect();
  const said = q('[data-testid=toast]'), main = q('.main'), eye = q('[data-testid=user-password-toggle]'), about = q('.page-head .subtitle');
  const acts = [...document.querySelectorAll('.page-head .page-actions > .btn')].map(r).filter(b => b.width > 0).sort((a, b) => a.left - b.left);
  if (!said || !main || !eye || !about || acts.length !== 3) return ['a part is missing: ' + JSON.stringify([!!said, !!main, !!eye, !!about, acts.length])];
  if (r(said).bottom > r(main).top + 1) out.push(`the message ends at ${Math.round(r(said).bottom)} px, over the page, which starts at ${Math.round(r(main).top)} px`);
  const css = getComputedStyle(eye), b = r(eye), box = r(eye.closest('.field-box')), clear = css.borderRightColor === 'rgba(0, 0, 0, 0)' ? parseFloat(css.borderRightWidth) : 0;
  if (box.right - (b.right - clear) < 3 || b.top + clear - box.top < 3 || box.bottom - (b.bottom - clear) < 3) out.push('the show button of the password is not drawn inside its box');
  if (b.width < 43.5 || b.height < 43.5) out.push(`the show button of the password is a target of ${b.width} x ${b.height} px`);
  const words = document.createRange(); words.selectNodeContents(about);
  if (new Set([...words.getClientRects()].filter(x => x.width > 0).map(x => Math.round(x.top))).size > 1) out.push('the address under the name is broken over two lines');
  if (acts.some(x => Math.abs(x.top - acts[0].top) > 1 || Math.abs(x.height - acts[0].height) > 1)) out.push('the buttons of the header are not one row');
  const edges = r(q('.breadcrumbs'));
  if (Math.abs(acts[0].left - edges.left) > 1 || Math.abs(acts[2].right - edges.right) > 1) out.push(`the buttons of the header reach from ${Math.round(acts[0].left)} to ${Math.round(acts[2].right)} px, the page from ${Math.round(edges.left)} to ${Math.round(edges.right)} px`);
  return out;
})()"#;

/// Save the open form, once the message of an earlier save is gone.
async fn save(a: &Admin) -> Result<(), String> {
    a.wait_until("the last message to go", "!document.querySelector('[data-testid=toast]')").await?;
    a.click("[data-testid=user-save]").await?;
    a.wait_toast("User saved").await
}

/// The person with the limited role changes the last name and the status of `id`, and the last name again; the admin gives a first name before the
/// first save, which the form then shows and keeps. A new address is refused by its name.
async fn work(t: &Target, a: &Admin, id: &str) -> Result<(), String> {
    closed::form(a, id).await?;
    closed::settings(a).await?;
    a.goto(&format!("/admin/users/{id}")).await?;
    a.wait("[data-testid=user-last-name]").await?;
    a.settled().await?;
    let path = format!("/users/{id}");
    let answer = t.call(Request::new("PATCH", &path).token(Some(&kit::admin(t).await?)).body(json!({"first_name": GIVEN}))).await;
    if answer.status != 200 {
        return Err(format!("the first name: {} {}", answer.status, answer.text));
    }
    a.set_value("[data-testid=user-last-name]", "Helper").await?;
    a.choose("[data-testid=user-status]", "suspended").await?;
    // The first save on a phone, where the message has the least room beside the form (review of issue #1257).
    kit::sized(a, 390, 844).await?;
    save(a).await?;
    // The form follows the save at once, the header only when the page has read the person again: until then the address is the title, and no
    // address stands under it.
    let shown = format!("document.querySelector('[data-testid=user-first-name]')?.value === {GIVEN:?}");
    a.wait_until("the first name somebody else gave", &shown).await?;
    a.wait_until("the name as the title", "document.querySelector('.page-head .subtitle')").await?;
    let faults: Vec<String> = a.eval(PHONE).await?;
    if !faults.is_empty() {
        return Err(format!("the page of a person at 390 px: {}", faults.join("; ")));
    }
    let dir = crate::shots::review_dir(1257).await?;
    for (w, h) in [(390u32, 844u32), (1440, 900)] {
        kit::sized(a, w, h).await?;
        a.screenshot(&dir.join(format!("after-save-{w}x{h}.png"))).await?;
    }
    a.set_value("[data-testid=user-last-name]", "Helped").await?;
    save(a).await?;
    // The box of the address is locked (issue #1249); the server refuses the address all the same, which is shown with the box opened by hand.
    a.eval::<bool>("(() => { document.querySelector('[data-testid=user-email]').disabled = false; return true; })()").await?;
    a.set_value("[data-testid=user-email]", "people-fields-other@example.com").await?;
    a.click("[data-testid=user-save]").await?;
    a.text_when("[data-testid=error-alert]", |said| said.contains("\"email\"")).await.map(|_| ())
}

async fn run(t: &Target, base: &str, made: &Made) -> Result<String, String> {
    remove_helped(t).await?;
    let role = kit::seed(t, made, &MAKE).await?;
    let id = make_user(t, &kit::admin(t).await?, HELPED, &[]).await?;
    // Signed in on one device, so the Sessions tab has a row that a whole grant could sign out (issue #1480).
    crate::steps::auth::accounts::api_login(t, HELPED, PASSWORD).await?;
    let a = kit::open_as(base, "admin@example.com", crate::password::demo()).await?;
    let limited = limit(&a, &role).await;
    a.close().await;
    limited?;
    stored(t, &role).await?;
    let a = kit::open_as(base, MAKE.email, PASSWORD).await?;
    let worked = work(t, &a, &id).await;
    a.close().await;
    worked?;
    let after = t.call(Request::new("GET", &format!("/users/{id}")).token(Some(&kit::admin(t).await?))).await;
    let person = after.data();
    if person["first_name"] != GIVEN || person["last_name"] != "Helped" || person["status"] != "suspended" || person["email"] != HELPED {
        return Err(format!("the person is stored as {person}"));
    }
    Ok("Users offers Some for See, Add and Edit and not for Delete; the panel of an area asks only which fields, in words, at 1440 and 390 px; the grant holds the ticked fields; the person who holds the role changed the last name and the status of somebody without undoing the first name the admin gave meanwhile, and a new email address was refused by name; the form of a person has the address and the roles locked with one note and no sign-out or reset in its Sessions tab, and the settings page locks the default language with one note (issue #1249)".into())
}
