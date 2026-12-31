//! The Roles & permissions page (issue #106): a role page with tabs, an "In plain words" box and the Access table. With the keyboard
//! (and the mouse for the second row of the rule), a role gets read access to a collection (All), then an edit limited by a rule built
//! from rows and to some fields (the side panel); the plain words follow, the API holds the grant and the policy, the Some cell has its
//! own colour and a note, and axe-core finds nothing with the panel open and on the four tabs. On a phone the table is cards.

use super::roles_keys::{choose, level_is, make_role, pick_views, stored};
use super::{roles_look, roles_rule_words};
use super::roles_owner::{owner_question, person_on_number_keys};
use super::roles_phone;
use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::{json, Value};

crate::steps::auto_step!("roles-page", 271, |c, r| {
    if let Some(admin) = c.admin {
        roles_page(admin, c.target, r).await;
    }
});

/// The filter the rows of the panel make: the status is draft, and the title is the signed-in person (a text field can hold the id;
/// the author, a link to number keys, cannot, issue #1288).
fn expected() -> Value {
    json!({"_and": [
        {"status": {"_eq": "draft"}},
        {"title": {"_eq": {"_fn": "auth.uid"}}}
    ]})
}

/// The role page: the tabs, the plain words of an empty role, and read access (All) from the menu with Enter and the arrow keys.
async fn read_access(a: &Admin, role: &str) -> Result<String, String> {
    a.goto(&format!("/admin/roles/{role}")).await?;
    a.wait("[data-testid=permissions-table]").await?;
    let tabs: usize = a.count("[role=tab]").await;
    let said: String = a.text("[data-testid=plain-words]").await?;
    if tabs != 4 || !said.contains("cannot use any collection yet") {
        return Err(format!("{tabs} tabs; the plain words say {said:?}"));
    }
    choose(a, "articles-select", 1).await?;
    level_is(a, "articles-select", "all").await?;
    a.wait_until("the plain words", "document.querySelector('[data-testid=plain-words]').innerText.includes('can see all articles')")
        .await?;
    Ok("4 tabs; an empty role says it cannot use any collection yet; All from the menu with Enter and the arrow keys; the plain words said \"… can see all articles\"".into())
}

/// The panel says in words what it is about, and a See or Delete panel has no question about what may be saved.
async fn words_of_the_panel(a: &Admin) -> Result<String, String> {
    a.wait("[data-testid=access-panel]").await?;
    let text: String = a.text("[data-testid=access-panel]").await?;
    // The title is the same whatever is chosen, the sentence at the bottom follows the choice (all items, until another is chosen), each question has a line of help.
    let helps = a.count("[data-testid=access-panel] .panel-q-help").await;
    let border: String = a
        .eval("getComputedStyle(document.querySelector('[data-testid=panel-remove]')).borderTopWidth")
        .await?;
    if !text.contains(": edit articles") || !text.contains("can edit all articles") || text.contains("Say how far") || helps != 3 || border == "0px" {
        return Err(format!("the panel says {text:?}, has {helps} lines of help, and Remove access has a border of {border}"));
    }
    let on_delete: bool = {
        a.click("[data-testid=panel-cancel]").await?;
        choose(a, "articles-delete", 2).await?;
        a.wait("[data-testid=access-panel]").await?;
        let asked = a.count("[data-testid=panel-save-scope]").await;
        let items = a.count("[data-testid=panel-items]").await;
        a.click("[data-testid=panel-cancel]").await?;
        asked == 0 && items == 1
    };
    if !on_delete {
        return Err(
            "the Delete panel asks what may be saved, or has no question about items".into(),
        );
    }
    choose(a, "articles-update", 2).await?;
    a.wait("[data-testid=access-panel]").await?;
    Ok("the panel is titled \"… : edit articles\" and its sentence at the bottom says \"… can edit all articles\" (it follows the choice), has a line of help under each of its three questions and no \"Say how far\" line, Remove access has a border like the other buttons, and a Delete panel does not ask what may be saved".into())
}

/// The rule builder: a row without a value is refused in the panel, then two rows are filled (the second with the signed-in person),
/// some fields are chosen, and the live sentence and the buttons are there.
async fn builder(a: &Admin) -> Result<String, String> {
    a.wait_until(
        "the focus in the panel",
        "!!document.activeElement?.closest('[role=dialog]')",
    )
    .await?;
    let start = a.focused().await;
    a.press("ArrowRight").await?;
    a.press("ArrowRight").await?;
    if let Err(e) = a.wait("[data-testid=panel-items-rule-value-0]").await {
        return Err(format!(
            "{e}; the focus started on {start:?} and is on {:?}",
            a.focused().await
        ));
    }
    a.tab_to("panel-save", 60).await?;
    a.press("Enter").await?;
    a.wait_until(
        "the refusal in the panel",
        "document.querySelector('[data-testid=access-panel]').innerText.includes('Give a value for status')",
    )
    .await?;
    let looks = roles_look::rule_rows(a).await?;
    let words = roles_rule_words::rule_words(a).await?;
    a.eval::<bool>("(document.querySelector('[data-testid=panel-items-rule-add]').focus(), true)")
        .await?;
    a.press("Enter").await?;
    if let Err(e) = a.wait("[data-testid=panel-items-rule-value-1]").await {
        let panel: String = a.text("[data-testid=access-panel]").await?;
        return Err(format!("{e}; the panel says {panel:?}"));
    }
    a.choose("[data-testid=panel-items-rule-field-1]", "title")
        .await?;
    a.eval::<bool>(
        "(document.querySelector('[data-testid=panel-items-rule-value-1]').focus(), true)",
    )
    .await?;
    a.insert_text("the signed-in person").await?;
    a.wait_until(
        "the live sentence",
        "document.querySelector('[data-testid=panel-summary]').innerText.includes('Title is the signed-in person')",
    )
    .await?;
    let buttons: Vec<String> = a
        .eval("[...document.querySelectorAll('[data-testid=access-panel] .panel-foot button')].map(b => b.innerText.trim())")
        .await?;
    if buttons != ["Remove access", "Cancel", "Done"] {
        return Err(format!("the footer has the buttons {buttons:?}"));
    }
    Ok(format!("a row without a value was refused; {looks}; {words}; two rows were filled in (Status is “Draft”, Title is the signed-in person); the live sentence says so; the footer has Remove access, Cancel and Done"))
}

/// The fields are chosen, axe-core finds nothing with the panel open, and Done saves.
async fn fields_and_save(a: &Admin) -> Result<String, String> {
    pick_views(a).await?;
    // Done turned from grey to blue when the last value of the rule was committed; axe reads the colours once that has finished.
    a.wait_until("the colour of Done to settle", "document.getAnimations().filter(x => !x.effect?.target?.closest?.('[data-ambient=true]')).length === 0")
        .await?;
    let open_found: Vec<String> = a.axe().await?.iter().map(|v| v.describe()).collect();
    if !open_found.is_empty() {
        return Err(format!(
            "axe-core with the panel open: {}",
            open_found.join(" | ")
        ));
    }
    a.press("Enter").await?;
    a.wait_toast("Access saved").await?;
    level_is(a, "articles-update", "some").await?;
    Ok("some fields were chosen with Tab and Space, axe-core found nothing with the panel open, and Done saved".into())
}

/// The plain words and the API agree with what was chosen, and the Some cell has its own colour and a note.
async fn agree(a: &Admin, t: &Target, token: &str, role: &str) -> Result<String, String> {
    a.wait_until("the plain words", "document.querySelector('[data-testid=plain-words]').innerText.includes('edit articles where Status')")
        .await?;
    let said: String = a.text("[data-testid=plain-words]").await?;
    if !said.contains("edit articles where Status is “Draft”") {
        return Err(format!("the plain words say {said:?}"));
    }
    let (grant, policy) = stored(t, token, role).await;
    let columns = grant["columns"].as_array().cloned().unwrap_or_default();
    let has = |c: &str| columns.iter().any(|x| x == c);
    if grant["effect"] != "allow" || !has("title") || has("views") {
        return Err(format!("the grant is {grant}"));
    }
    if policy["using"] != expected() {
        return Err(format!("the row policy is {policy}"));
    }
    let look: Vec<String> = a
        .eval("['select', 'update', 'delete'].map(p => { const b = document.querySelector('[data-testid=grant-articles-' + p + ']'); return getComputedStyle(b).backgroundColor; })")
        .await?;
    let even = roles_look::cells(a).await?;
    let note: String = a.text("[data-testid=level-articles-update-note]").await?;
    let tip = a.text_attr("[data-testid=grant-articles-update]", "title").await?;
    let distinct = look[0] != look[1] && look[1] != look[2] && look[0] != look[2];
    // A few words in the cell, the whole note in the tooltip.
    if !distinct || note != "by rule" || !tip.contains("when status is “draft”") {
        return Err(format!("the colours are {look:?}; the note says {note:?} and the tooltip {tip:?}"));
    }
    let fits = roles_look::fits(a).await?;
    Ok(format!("the plain words said \"… edit articles where Status is “Draft”\"; the API holds an allow with {} columns (not views) and the row policy; All, Some and No have three colours and Some says \"{note}\" under it; {even}; {fits}", columns.len()))
}

/// Blocked, then No, from the menu: the deny is there, and No takes the grant and its policy away.
async fn blocked_and_no(a: &Admin, t: &Target, token: &str, role: &str) -> Result<String, String> {
    choose(a, "articles-update", 3).await?;
    level_is(a, "articles-update", "blocked").await?;
    choose(a, "articles-update", 0).await?;
    level_is(a, "articles-update", "no").await?;
    for _ in 0..30 {
        let (grant, policy) = stored(t, token, role).await;
        if grant.is_null() && policy.is_null() {
            return Ok("Blocked set a deny; No took the grant and its row policy away".into());
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    Err("No left a grant or a policy behind".into())
}

/// axe-core on the permissions tab, and the other three tabs open.
async fn tabs(a: &Admin) -> Result<String, String> {
    a.settled().await?;
    let mut found: Vec<String> = a
        .axe()
        .await?
        .iter()
        .map(|v| format!("permissions: {}", v.describe()))
        .collect();
    for tab in ["members", "two-factor", "details"] {
        a.click(&format!("[data-testid=tab-{tab}]")).await?;
        a.settled().await?;
        found.extend(
            a.axe()
                .await?
                .iter()
                .map(|v| format!("{tab}: {}", v.describe())),
        );
    }
    if found.is_empty() {
        Ok("axe-core found 0 violations on the four tabs".into())
    } else {
        Err(found.join(" | "))
    }
}

pub(crate) async fn roles_page(a: &Admin, t: &Target, r: &mut Report) {
    let checked: Result<String, String> = async {
        let token = t.admin_token().await?;
        let role = make_role(t, &token).await?;
        let result = async {
            let one = read_access(a, &role).await?;
            choose(a, "articles-update", 2).await?;
            let two = words_of_the_panel(a).await?;
            let three = owner_question(a).await?;
            let three = format!("{three}; {}", builder(a).await?);
            let three = format!("{three}; {}", person_on_number_keys(a, t, &token, &role).await?);
            let four = fields_and_save(a).await?;
            let five = agree(a, t, &token, &role).await?;
            let six = roles_phone::cards(a).await?;
            let seven = blocked_and_no(a, t, &token, &role).await?;
            let eight = tabs(a).await?;
            Ok(format!(
                "{one}; {two}; {three}; {four}; {five}; {six}; {seven}; {eight}"
            ))
        }
        .await;
        t.call(Request::new("DELETE", &format!("/roles/{role}")).token(Some(&token)))
            .await;
        result
    }
    .await;
    match checked {
        Ok(d) => r.record("roles-page", true, d),
        Err(e) => r.record("roles-page", false, format!("{e} (at {})", a.path().await)),
    }
}
