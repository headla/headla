//! Part of the step `role-based-on-page` (issue #1471): a person who may only read roles opens the page of a role based on another. The cell
//! of the base is one button that says the level and the base and opens the base; every other level and "Does not apply" is a flat box of the
//! same width and height, so the cells of a row have one shape. Light pictures go to `shots/review-1471/`.
//!
//! The closest step is `role-settings` (`role_settings.rs`), whose reader opens a role without a base; it cannot be extended, because the
//! roles with a base are made by the step this is a part of.

use super::role_based_on_levels::{at_the_top, some_note_is_cut, LONG, SIZES};
use super::role_based_on_page::{open_table, CUT_NOTES};
use crate::clean::{self, Names};
use crate::driver::Admin;
use crate::steps::auth::accounts::{make_user, PASSWORD};
use crate::steps::ui::faults::measured;
use crate::target::{Request, Target};
use serde_json::json;

const READER: &str = "based-on-reader@example.com";
const ROLE: &str = "Roles reader 1471";
const NAMES: Names<'static> = Names { users: &[READER], roles: &[ROLE], ..Names::NONE };

/// The read-only cells of a row have one shape (issue #1471, second review): the button of an inherited cell, the levels beside it and "Does
/// not apply" are of one width and one height, 44 px or more, fill their cell and have the same corners; nothing opens a menu.
const LOOK: &str = "(() => { const out = [], box = e => e.getBoundingClientRect(); \
    const cells = '.level-btn, .level-na', rows = [...document.querySelectorAll('.access-table tbody tr:not(.group-row)')]; \
    if (!rows.some(r => r.querySelector('[data-inherited]') && r.querySelector('.level-static'))) out.push('no level of the role in the row of an inherited cell'); \
    rows.forEach(r => { const all = [...r.querySelectorAll(cells)].filter(c => box(c).height > 0); \
    const kinds = new Set(all.map(c => `${Math.round(box(c).width)} x ${Math.round(box(c).height)} px, corners ${getComputedStyle(c).borderTopLeftRadius}`)); \
    if (kinds.size > 1) out.push(`${r.dataset.testid}: the cells are ${[...kinds].join(' and ')}`); \
    all.forEach(c => { if (box(c).height < 43.5) out.push(`${c.innerText} is ${box(c).height} px high`); \
    if (box(c).width < box(c.closest('td')).width - 13) out.push(`${c.innerText} does not fill its cell`); \
    if (c.scrollHeight > c.clientHeight + 1) out.push(`${c.innerText} does not fit its cell`); }); }); \
    if (document.querySelector('.access-table [data-testid^=grant-][aria-haspopup]')) out.push('a cell opens a menu'); return out; })()";

/// Staff is based on `lead`, whose name is long and which blocks the read of `row`.
pub(super) async fn reads_only(base: &str, t: &Target, token: &str, roles: (&str, &str, &str)) -> Result<String, String> {
    clean::leftovers(t, token, NAMES).await?;
    let result = match make_reader(t, token, roles.2).await {
        Ok(()) => in_browser(base, roles).await,
        Err(e) => Err(e),
    };
    let cleaned = clean::leftovers(t, token, NAMES).await;
    result.and_then(|said| cleaned.map(|()| said))
}

/// A person whose only role may see the roles, `row` and the site settings (whose row has two cells that do not apply).
async fn make_reader(t: &Target, token: &str, row: &str) -> Result<(), String> {
    let role = t.call(Request::new("POST", "/roles").token(Some(token)).body(json!({"name": ROLE}))).await;
    let id = role.data()["id"].as_str().map(String::from).ok_or_else(|| format!("the role of the reader: {} {}", role.status, role.text))?;
    for on in ["headla:roles", row, "site_settings"] {
        let grant = json!({"role": id, "collection": on, "privilege": "select", "effect": "allow"});
        let made = t.call(Request::new("POST", "/permissions").token(Some(token)).body(grant)).await;
        if made.status >= 300 {
            return Err(format!("the grant to see {on}: {} {}", made.status, made.text));
        }
    }
    make_user(t, token, READER, &[&id]).await.map(|_| ())
}

async fn in_browser(base: &str, roles: (&str, &str, &str)) -> Result<String, String> {
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    let result = read(&a, roles).await;
    let page = a.path().await;
    a.close().await;
    result.map_err(|e| format!("the reader: {e} (page {page:?})"))
}

async fn read(a: &Admin, (staff, lead, row): (&str, &str, &str)) -> Result<String, String> {
    a.goto("/admin/").await?;
    a.sign_in(READER, PASSWORD).await?;
    open_table(a, staff).await?;
    let button = format!("[data-testid=inherited-{row}-select]");
    a.wait(&button).await?;
    let level: String = a.eval(&format!("document.querySelector('[data-testid=level-{row}-select]').dataset.level")).await?;
    let said = a.text(&button).await?;
    if level != "blocked" || !said.contains("Blocked") || !said.contains(&format!("from {LONG}")) {
        return Err(format!("the cell is {level:?} and reads {said:?}"));
    }
    let dir = crate::shots::review_dir(1471).await?;
    measured::light_shots_at(a, &dir, "reader-long-base-name", &format!("({}, [...{LOOK}, ...{CUT_NOTES}])", at_the_top(row)), &SIZES).await?;
    a.resize(1440, 900).await?;
    some_note_is_cut(a).await?;
    a.click(&button).await?;
    a.wait_until("the base", &format!("location.pathname.endsWith('/{lead}')")).await?;
    Ok("a person who may only read the role sees the level of the base and a press opens it, beside cells of the same width and height".into())
}
