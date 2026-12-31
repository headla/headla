//! A grant to read people that is limited to some fields (issue #1142), from the Access table to what the person sees. The closest step is
//! `people-fields` (`users/field_rules.rs`), which limits what a role may change of people and works in the form of one person; this one
//! limits what a role may read and checks what is not there on the pages that show people, so it is a file of its own.
//!
//! The administrator opens a role, finds "Some" for reading Users and for changing them, and picks the first and the last name: the
//! panel asks only for fields, names them in words and says the choice in a sentence. The person who holds the role then finds a list of
//! people with names only, a person's page without the other boxes and tabs, and a person picker without addresses. Pictures of the panel,
//! the list, the page and the picker at 1440 and 390 px go to `shots/review-1142/`, those of a hidden status and of an item made by
//! a person without a name to read (issue #1356) to `shots/review-1356/`. What the step makes is removed on every path.

use super::manager_kit::{self as kit, Made, Spec};
use crate::clean::{self, Names};
use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::{json, Value};

crate::steps::auto_step!("people-read-fields", 99, |c, r| {
    let (began, made) = (std::time::Instant::now(), Made::default());
    let work = run(c.target, c.base, &made);
    kit::finish("people-read-fields", r, (c.target, &made, began), work).await;
});

/// The person who reads some fields of people: the grant on people is given in the browser.
const MAKE: Spec = Spec {
    email: "people-fields-reader@example.com",
    role: "Name reader",
    grants: &[("headla:roles", "select")],
};

/// The collection whose items name a person.
const TASKS: &str = "people_fields_tasks";
const OURS: Names<'static> = Names { collections: &[TASKS], ..Names::NONE };

const SEE: &str = "[data-testid=\"grant-headla:users-select\"]";
const SEE_LIST: &str = "[data-testid=\"level-headla:users-select-list\"]";
const SEE_SOME: &str = "[data-testid=\"level-headla:users-select-some\"]";
const EDIT: &str = "[data-testid=\"grant-headla:users-update\"]";
const EDIT_LIST: &str = "[data-testid=\"level-headla:users-update-list\"]";

/// The levels an open menu of the Access table offers, by their words.
async fn offered(a: &Admin, list: &str) -> Result<Vec<String>, String> {
    a.eval(&format!("[...document.querySelectorAll({:?})].map(e => e.innerText.trim())", format!("{list} [role=menuitem]"))).await
}

/// The panel of the cell: whether it asks for items, the names of the fields, the ticked ones and the sentence.
const PANEL: &str = "(() => { const boxes = [...document.querySelectorAll('[data-testid=panel-field-list] [role=checkbox]')]; \
    const name = b => b.innerText.trim(); \
    return { items: !!document.querySelector('[data-testid^=panel-items]'), fields: boxes.map(name), ticked: boxes.filter(b => b.getAttribute('aria-checked') === 'true').map(name), \
      cut: [...document.querySelectorAll('[data-testid=panel-field-list] *')].filter(e => e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflow !== 'visible' && e.innerText).length, \
      said: document.querySelector('[data-testid=panel-summary]').innerText }; })()";

#[derive(serde::Deserialize)]
struct Panel {
    items: bool,
    fields: Vec<String>,
    ticked: Vec<String>,
    cut: usize,
    said: String,
}

const FIELDS: [&str; 8] = ["Email", "First name", "Last name", "Roles", "Status", "Last sign-in", "Time zone", "Locked until"];

/// The pictures of this step: their names begin with its own.
async fn pictured(a: &Admin, (issue, name): (u32, &str)) -> Result<(), String> {
    kit::pictured(a, (issue, &format!("people-fields-{name}"))).await
}

/// The administrator limits what the role `id` reads of people to the two names.
async fn limit(a: &Admin, id: &str) -> Result<(), String> {
    a.goto(&format!("/admin/roles/{id}")).await?;
    a.wait(SEE).await?;
    a.settled().await?;
    a.open_menu(EDIT, EDIT_LIST).await?;
    let edit = offered(a, EDIT_LIST).await?;
    a.press("Escape").await?;
    a.open_menu(SEE, SEE_LIST).await?;
    let see = offered(a, SEE_LIST).await?;
    if see != ["No", "All", "Some", "Blocked"] || edit != see {
        return Err(format!("reading Users offers {see:?} and changing them {edit:?}"));
    }
    a.click(SEE_SOME).await?;
    a.click("[data-testid=panel-fields-some]").await?;
    a.wait("[data-testid=panel-field-list]").await?;
    for hidden in ["email", "roles", "status", "last_access", "time_zone", "locked_until"] {
        a.click(&format!("[data-testid=panel-field-{hidden}]")).await?;
    }
    a.settled().await?;
    let p: Panel = a.eval(PANEL).await?;
    let sentence = "Name readers can see all users, only the fields First name, Last name.";
    if p.items || p.fields != FIELDS || p.ticked != ["First name", "Last name"] || p.cut != 0 || !p.said.contains(sentence) {
        return Err(format!("the panel asks for items: {}, names {:?}, ticks {:?}, cuts {}, says {:?}", p.items, p.fields, p.ticked, p.cut, p.said));
    }
    pictured(a, (1142, "panel")).await?;
    a.click("[data-testid=panel-save]").await?;
    a.wait_until("the cell to say some fields", "document.querySelector('[data-testid=\"level-headla:users-select\"]')?.innerText.replace(/\\s+/g, ' ').includes('some fields')").await
}

/// Whether the page shows no address, status or role of anybody: no "@" in the main area, and none of the elements `gone`.
async fn hides(a: &Admin, at: &str, gone: &[&str]) -> Result<(), String> {
    a.settled().await?;
    let text = a.text("main").await?;
    if text.contains('@') || text.contains("Active") {
        return Err(format!("{at} shows a hidden value: {text:?}"));
    }
    for testid in gone {
        if a.count(&format!("[data-testid={testid}]")).await != 0 {
            return Err(format!("{at} still has {testid}"));
        }
    }
    Ok(())
}

/// What the notice of a read-only page says to a person who reads some fields only.
const WHY: &str = "Your role shows only some details of people, and does not let you change them.";

/// The list and the page of the demo editor (`editor`), as the person who reads names only.
async fn people(a: &Admin, editor: &str) -> Result<(), String> {
    a.goto("/admin/users").await?;
    a.wait("[data-testid=user-row]").await?;
    hides(a, "the list", &[]).await?;
    let heads: Vec<String> = a.eval("[...document.querySelectorAll('[data-testid=users-table] [role=columnheader]')].map(e => e.innerText.trim()).filter(Boolean)").await?;
    let text = a.text("[data-testid=users-table]").await?;
    if !a.text("main").await?.contains(WHY) {
        return Err("the list does not say that it shows only some details".to_string());
    }
    if heads != ["Name"] || !text.contains("Erin Editor") || !text.contains("Mara Lindqvist") {
        return Err(format!("the list has the columns {heads:?} and reads {text:?}"));
    }
    pictured(a, (1142, "list")).await?;
    a.goto(&format!("/admin/users/{editor}")).await?;
    a.wait("[data-testid=user-first-name]").await?;
    let gone = ["user-email", "user-status", "user-time-zone", "tab-roles", "tab-sessions"];
    hides(a, "the person's page", &gone).await?;
    let page = a.text("main").await?;
    if !page.contains(WHY) {
        return Err(format!("the person's page does not say that it shows only some details: {page:?}"));
    }
    pictured(a, (1142, "page")).await
}

/// The person picker of a new task lists the people by name, with nothing under it.
async fn picker(a: &Admin) -> Result<(), String> {
    a.goto(&format!("/admin/content/{TASKS}/new")).await?;
    a.wait("[data-testid=field-person]").await?;
    a.settled().await?;
    a.click("[data-testid=field-person]").await?;
    a.wait_until("the people", "[...document.querySelectorAll('.popover [role=option]')].some(o => o.innerText.includes('Erin Editor'))").await?;
    let options: Vec<String> = a.eval("[...document.querySelectorAll('.popover [role=option]')].map(o => o.innerText.trim())").await?;
    if options.iter().any(|o| o.contains('@') || o.contains('\n')) || !options.iter().any(|o| o == "Erin Editor") {
        return Err(format!("the picker offers {options:?}"));
    }
    pictured(a, (1142, "picker")).await
}

/// The collection of the tasks, which the role `id` may read and add to.
async fn tasks(t: &Target, token: &str, id: &str) -> Result<(), String> {
    clean::leftovers(t, token, OURS).await?;
    let fields = json!([{"field": "title", "type": "string"}, {"field": "person", "type": "uuid", "related_collection": "users"},
        {"field": "made_by", "type": "string", "meta": {"kind": ["user-created"]}}]);
    let grant = |privilege: &str| ("/permissions", json!({"role": id, "collection": TASKS, "privilege": privilege, "effect": "allow"}));
    let made = ("/collections", json!({"collection": TASKS, "meta": {"id_type": "number"}, "fields": fields}));
    for (path, body) in [made, grant("select"), grant("insert"), grant("update")] {
        let r = t.call(Request::new("POST", path).token(Some(token)).body(body)).await;
        if r.status >= 300 {
            return Err(format!("{path}: {} {}", r.status, r.text));
        }
    }
    Ok(())
}

/// Give the role `id` one more grant, or another list of fields for one it holds.
pub(super) async fn grant(t: &Target, token: &str, (id, on, privilege): (&str, &str, &str), columns: Value) -> Result<(), String> {
    let body = json!({"role": id, "collection": on, "privilege": privilege, "effect": "allow", "columns": columns});
    t.data(token, "POST", "/permissions", body).await;
    let held = t.data(token, "GET", &format!("/permissions?role={id}"), Value::Null).await;
    let given = held.as_array().into_iter().flatten().any(|g| g["collection"] == on && g["privilege"] == privilege && g["columns"] == columns);
    if given { Ok(()) } else { Err(format!("the role does not hold {privilege} on {on} with {columns}: {held}")) }
}

/// A person who may change people and may not read their status finds the reason where the password box was (issue #1356): the person may
/// still have an invite to accept.
async fn no_password(a: &Admin, editor: &str) -> Result<(), String> {
    a.goto(&format!("/admin/users/{editor}")).await?;
    a.wait("[data-testid=status-hidden-note]").await?;
    hides(a, "the page of a person with a hidden status", &["user-password", "user-status", "invited-note"]).await?;
    let said = a.text("[data-testid=status-hidden-note]").await?;
    if said.trim() != "Your role does not show this person's status, so you cannot set a password for them here." {
        return Err(format!("in place of the password the page says {said:?}"));
    }
    if a.text("main").await?.contains("marks a required field") {
        return Err("the page explains the mark of a required field and has none".to_string());
    }
    pictured(a, (1356, "hidden-status")).await
}

/// On how many lines the date of each version stands.
const WHEN_LINES: &str = "[...document.querySelectorAll('[data-testid=versions-list] .version-when')].map(e => { \
    const text = document.createRange(); text.selectNodeContents(e); return new Set([...text.getClientRects()].map(r => Math.round(r.top))).size; })";

/// An item that the administrator made and drafted, read by one who may read neither the email nor the names of people (issue #1356): its
/// details, its versions and its draft say "Someone you cannot see", and nothing shows the id `maker`.
async fn unnamed(a: &Admin, item: &str, maker: &str) -> Result<(), String> {
    a.goto(&format!("/admin/content/{TASKS}/{item}")).await?;
    a.wait("[data-testid=draft-notice]").await?;
    if a.count("[data-testid=aside-item]").await == 0 {
        a.click("[data-testid=toggle-aside]").await?;
    }
    a.wait("[data-testid=versions-list] .version-btn").await?;
    a.settled().await?;
    for testid in ["draft-notice", "aside-details", "versions-list"] {
        let text = a.text(&format!("[data-testid={testid}]")).await?;
        if !text.contains("Someone you cannot see") || text.contains(maker) {
            return Err(format!("{testid} names the person who made the item as {text:?}"));
        }
    }
    // Issue #1417: the notice names the drafted field by its label, as the versions beside it do, never by its key.
    let notice = a.text("[data-testid=draft-notice]").await?;
    if !notice.contains("Changes: Title.") {
        return Err(format!("the draft notice does not name the field by its label: {notice:?}"));
    }
    pictured(a, (1356, "unnamed-person")).await?;
    // The panel is narrowest beside the page, where the line of a version breaks before the date and never inside it.
    let lines: Vec<usize> = a.eval(WHEN_LINES).await?;
    if lines.is_empty() || lines.iter().any(|n| *n != 1) {
        return Err(format!("the dates of the versions stand on {lines:?} lines"));
    }
    Ok(())
}

/// The item of `unnamed`: its id.
async fn drafted(t: &Target, token: &str) -> Result<String, String> {
    let ask = |method, path: String, title: &str| t.call(Request::new(method, &path).token(Some(token)).body(json!({"title": title})));
    let made = ask("POST", format!("/items/{TASKS}"), "Water the plants").await;
    let id = made.data()["id"].as_i64().ok_or_else(|| format!("the item: {} {}", made.status, made.text))?;
    let draft = ask("PATCH", format!("/items/{TASKS}/{id}/draft"), "Water all plants").await;
    if draft.status != 200 {
        return Err(format!("the draft: {} {}", draft.status, draft.text));
    }
    Ok(id.to_string())
}

/// `work` in a browser signed in as `email`, which is closed whatever came of it.
async fn as_person<F>(base: &str, (email, password): (&str, &str), work: impl FnOnce(Admin) -> F) -> Result<(), String>
where
    F: std::future::Future<Output = (Admin, Result<(), String>)>,
{
    let a = kit::open_as(base, email, password).await?;
    let (a, done) = work(a).await;
    a.close().await;
    done.map_err(|e| format!("{email}: {e}"))
}

async fn checks(t: &Target, base: &str, (token, id): (&str, &str)) -> Result<(), String> {
    tasks(t, token, id).await?;
    let (editor, maker) = (kit::person(t, "editor@example.com").await?, kit::person(t, "admin@example.com").await?);
    let item = drafted(t, token).await?;
    as_person(base, ("admin@example.com", crate::password::demo()), |a| async move {
        let done = limit(&a, id).await;
        (a, done)
    })
    .await?;
    as_person(base, (MAKE.email, crate::steps::auth::accounts::PASSWORD), |a| async move {
        let done = async {
            people(&a, &editor).await?;
            picker(&a).await?;
            grant(t, token, (id, "headla:users", "update"), Value::Null).await?;
            no_password(&a, &editor).await?;
            grant(t, token, (id, "headla:users", "select"), json!(["status"])).await?;
            unnamed(&a, &item, &maker).await
        }
        .await;
        (a, done)
    })
    .await
}

async fn run(t: &Target, base: &str, made: &Made) -> Result<String, String> {
    let id = kit::seed(t, made, &MAKE).await?;
    let token = kit::admin(t).await?;
    let done = checks(t, base, (&token, &id)).await;
    let cleaned = clean::leftovers(t, &token, OURS).await;
    done.and(cleaned)?;
    Ok("reading Users offers Some with its eight fields in words; a person limited to the names finds a list with one column, a page without the other boxes and tabs and with a note, and a person picker without addresses; a hidden status leaves no password box, and an item calls a person without a name to read someone they cannot see".to_string())
}
