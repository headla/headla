//! Parts of the step `role-based-on-page` (issue #1471): an own level is set over an inherited one from the page and taken away again; an own
//! All does not hide a Blocked of the base; the limits of the role and its base add up; "In plain words" counts the base; the long name of
//! a base is one line in the table and read whole at 390 and 360 px; a person who may only read the role gets the same levels, read-only
//! (`role_based_on_reader.rs`). Light pictures go to `shots/review-1471/`.
//!
//! The closest step is `role-based-on-page` (`role_based_on_page.rs`), whose parts these are; they could not stay in its file, which would
//! pass 300 lines.

use super::role_based_on_page::{open_table, CELL_LOOK, CUT_NOTES};
use super::role_based_on_reader::reads_only;
use crate::driver::Admin;
use crate::steps::ui::faults::measured;
use crate::target::{Request, Target};
use serde_json::{json, Value};

pub(super) const LONG: &str = "Regional editorial coordinators for translations";
pub(super) const SIZES: [(u32, u32); 3] = [(1440, 900), (390, 844), (360, 800)];

/// Staff is based on the author role when this starts, and has no level of its own; `lead` has none and no base.
pub(super) async fn own_levels(a: &Admin, t: &Target, token: &str, (staff, lead, row): (&str, &str, &str)) -> Result<String, String> {
    let set = set_over_the_base(a, staff, row).await?;
    let joined = joined(a, t, token, (staff, lead, row)).await?;
    Ok(format!("{set}; {joined}"))
}

/// Wait until the select cell of `row` shows `level`, from a base or not.
async fn level_is(a: &Admin, row: &str, level: &str, inherited: bool) -> Result<(), String> {
    let cell = format!("document.querySelector('[data-testid=level-{row}-select]')");
    a.wait_until(&format!("{level} in the cell of {row}"), &format!("{cell}?.dataset.level === '{level}' && !!{cell}.dataset.inherited === {inherited}")).await
}

/// On a phone: put the card of `row` right under the head of the page, which stays in view and whose height depends on its buttons, so that
/// a picture starts with a whole card.
pub(super) fn at_the_top(row: &str) -> String {
    format!(
        "(() => {{ const card = document.querySelector('[data-testid=grant-row-{row}]'), head = document.querySelector('.page-head'); \
         if (innerWidth < 760) for (let i = 0; i < 2; i++) document.querySelector('main').scrollTop += card.getBoundingClientRect().top - head.getBoundingClientRect().bottom - 8; \
         return true; }})()"
    )
}

/// Pick a level in the menu of the select cell of `row`.
async fn pick(a: &Admin, row: &str, level: &str) -> Result<String, String> {
    a.pick_from_menu(&format!("[data-testid=grant-{row}-select]"), &format!("[data-testid=level-{row}-select-{level}]")).await
}

/// The way to a base with a short name is one line, and the menu stands under its button and starts its heading where its items start.
const MENU_LOOK: &str = "(() => { const out = []; const m = document.querySelector('.popover-menu'), items = [...m.querySelectorAll('.menu-item')]; \
    const lines = e => { const r = document.createRange(); r.selectNodeContents(e); return new Set([...r.getClientRects()].map(c => Math.round(c.top))).size; }; \
    items.forEach(i => { if (lines(i.querySelector('span:not(.menu-item-icon)')) > 1) out.push(`${i.innerText} takes two lines`); }); \
    const label = document.createRange(); label.selectNodeContents(m.querySelector('.menu-label')); \
    if (Math.abs(label.getBoundingClientRect().left - items[0].querySelector('.menu-item-icon').getBoundingClientRect().left) > 1.5) out.push('the heading does not start where the items start'); \
    const b = m.closest('.level-cell').querySelector('.level-btn').getBoundingClientRect(); \
    if (m.getBoundingClientRect().top < b.bottom - 1) out.push('the menu covers what is above its button'); return out; })()";

async fn plain(a: &Admin) -> Result<String, String> {
    a.text("[data-testid=plain-words]").await
}

/// Blocked is set over the All of the base, and No takes it away: the level of the base is back.
async fn set_over_the_base(a: &Admin, staff: &str, row: &str) -> Result<String, String> {
    open_table(a, staff).await?;
    level_is(a, row, "all", true).await?;
    let words = plain(a).await?;
    if words.contains("cannot use any collection yet") || !words.contains(" can ") {
        return Err(format!("a role with only the access of its base reads {words:?}"));
    }
    let dir = crate::shots::review_dir(1471).await?;
    for (w, h) in SIZES {
        a.resize(w, h).await?;
        a.eval::<bool>(&at_the_top(row)).await?;
        a.settled().await?;
        a.open_menu(&format!("[data-testid=grant-{row}-select]"), &format!("[data-testid=level-{row}-select-list]")).await?;
        a.settled().await?;
        let mut cut: Vec<String> = a.eval("[...document.querySelectorAll('.popover-menu, .popover-menu *')].filter(e => e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).display !== 'inline').map(e => `${e.innerText} is cut off`)").await?;
        cut.extend(a.eval::<Vec<String>>(MENU_LOOK).await?);
        if !cut.is_empty() {
            return Err(format!("the menu of an inherited cell at {w} px: {}", cut.join("; ")));
        }
        a.screenshot(&dir.join(format!("inherited-cell-menu-light-{w}.png"))).await?;
        a.press("Escape").await?;
        a.wait_until("the menu to close", "!document.querySelector('.popover-menu')").await?;
    }
    a.resize(1440, 900).await?;
    let mut menu = pick(a, row, "blocked").await?;
    level_is(a, row, "blocked", false).await?;
    menu += &pick(a, row, "no").await?;
    level_is(a, row, "all", true).await?;
    Ok(format!("the page sets Blocked over an inherited All and takes it away again, and the plain words count the base{menu}"))
}

/// Make the grant `body` and give its id.
async fn grant(t: &Target, token: &str, body: Value) -> Result<i64, String> {
    let made = t.call(Request::new("POST", "/permissions").token(Some(token)).body(body)).await;
    made.data()["id"].as_i64().filter(|_| made.status < 300).ok_or_else(|| format!("a grant: {} {}", made.status, made.text))
}

async fn patch(t: &Target, token: &str, role: &str, body: Value) -> Result<(), String> {
    let r = t.call(Request::new("PATCH", &format!("/roles/{role}")).token(Some(token)).body(body)).await;
    if r.status == 200 { Ok(()) } else { Err(format!("the change of a role: {} {}", r.status, r.text)) }
}

/// On a base with a long name that blocks the read and lists fields for the edit, while the role allows the read and lists another field.
async fn joined(a: &Admin, t: &Target, token: &str, (staff, lead, row): (&str, &str, &str)) -> Result<String, String> {
    patch(t, token, lead, json!({"name": LONG})).await?;
    let fields = two_fields(t, token, row).await?;
    let mut own = vec![];
    for (role, privilege, effect, columns) in [
        (lead, "select", "deny", Value::Null),
        (lead, "update", "allow", json!([fields[0]])),
        (staff, "select", "allow", Value::Null),
        (staff, "update", "allow", json!([fields[1]])),
    ] {
        let id = grant(t, token, json!({"role": role, "collection": row, "privilege": privilege, "effect": effect, "columns": columns})).await?;
        own.push(id);
    }
    patch(t, token, staff, json!({"based_on": lead})).await?;
    open_table(a, staff).await?;
    let base: String = a.eval("location.origin").await?;
    let result = match shown(a, row).await {
        Ok(said) => reads_only(&base, t, token, (staff, lead, row)).await.map(|reader| format!("{said}; {reader}")),
        Err(e) => Err(e),
    };
    // The steps after this one start from two roles without a level.
    for id in own {
        let gone = t.call(Request::new("DELETE", &format!("/permissions/{id}")).token(Some(token))).await;
        if gone.status >= 300 {
            return Err(format!("the end of a grant: {} {}", gone.status, gone.text));
        }
    }
    result
}

/// Two fields of the collection `row`, neither its key.
async fn two_fields(t: &Target, token: &str, row: &str) -> Result<Vec<String>, String> {
    let got = t.call(Request::new("GET", &format!("/fields/{row}")).token(Some(token))).await;
    let fields = got.data().as_array().cloned().unwrap_or_default();
    let names = fields.iter().filter_map(|f| f["field"].as_str()).filter(|f| *f != "id");
    let two: Vec<String> = names.map(String::from).take(2).collect();
    if two.len() == 2 { Ok(two) } else { Err(format!("{row} has no two fields: {}", got.text)) }
}

/// At 1440 px the long name does not fit, so that `CUT_NOTES` had something to look at.
pub(super) async fn some_note_is_cut(a: &Admin) -> Result<(), String> {
    let cut: usize = a.eval("[...document.querySelectorAll('[data-inherited] .level-note')].filter(n => n.scrollWidth > n.clientWidth).length").await?;
    if cut > 0 { Ok(()) } else { Err("no long name is cut at 1440 px, so nothing shows that the tooltip says it whole".into()) }
}

async fn shown(a: &Admin, row: &str) -> Result<String, String> {
    level_is(a, row, "blocked", true).await?;
    let read = a.text(&format!("[data-testid=level-{row}-select-note]")).await?;
    let edit = a.text(&format!("[data-testid=level-{row}-update-note]")).await?;
    let words = plain(a).await?;
    if read != format!("from {LONG}") || edit != format!("also from {LONG}") || !words.contains(" but cannot see them") || !words.contains(&format!("What is set on {LONG} counts here too.")) {
        return Err(format!("the cells read {read:?} and {edit:?}, the plain words {words:?}"));
    }
    let dir = crate::shots::review_dir(1471).await?;
    let look = format!("({}, [...{CELL_LOOK}, ...{CUT_NOTES}])", at_the_top(row));
    measured::light_shots_at(a, &dir, "long-base-name", &look, &SIZES).await?;
    a.resize(1440, 900).await?;
    some_note_is_cut(a).await?;
    a.open_menu(&format!("[data-testid=grant-{row}-select]"), &format!("[data-testid=level-{row}-select-list]")).await?;
    let own: String = a.eval("document.querySelector('.popover-menu [aria-current=true]').dataset.testid").await?;
    a.press("Escape").await?;
    if own != format!("level-{row}-select-all") {
        return Err(format!("the menu marks {own} as the own level"));
    }
    Ok("an own All does not hide the Blocked of the base, limits add up, and a long name of the base is one line in the table, whole in the tooltip and the name for a screen reader, and read whole on a phone".into())
}
