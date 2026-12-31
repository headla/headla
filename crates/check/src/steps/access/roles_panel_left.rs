//! The side panel of the Access table while its save runs, and when the server refuses it half-way (issue #1350): the save goes on when the
//! panel is closed, what it says and does reaches only the cell it was sent for, a refusal says which part was saved, and an access removed
//! meanwhile stays removed.
//!
//! The closest step is `roles-page` (roles_page.rs), which saves the same panel; it is near the 300-line limit and lets every request
//! through, so the held and refused requests are a step of their own.

use super::roles_gone::gone;
use super::roles_keys::{choose, level_is, make_role, stored};
use super::roles_owner::shoot;
use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::{json, Value};

crate::steps::auto_step!("roles-panel-left", 272, |c, r| {
    let Some(a) = c.admin else { return };
    match left(a, c.target).await {
        Ok(d) => r.record("roles-panel-left", true, d),
        Err(e) => r.record("roles-panel-left", false, format!("{e} (at {})", a.path().await)),
    }
});

/// What the server answers in place of the grant: `{"title":"Service Unavailable","status":503,"detail":"The server is busy. Try
/// again in a moment.","code":"SERVICE_UNAVAILABLE","errors":[]}`, in base64.
const BUSY: &str = "eyJ0aXRsZSI6IlNlcnZpY2UgVW5hdmFpbGFibGUiLCJzdGF0dXMiOjUwMywiZGV0YWlsIjoiVGhlIHNlcnZlciBpcyBidXN5LiBUcnkgYWdhaW4gaW4gYSBtb21lbnQuIiwiY29kZSI6IlNFUlZJQ0VfVU5BVkFJTEFCTEUiLCJlcnJvcnMiOltdfQ==";
/// What the panel says then: the part that was saved, and why the rest was not.
const RULE_ONLY: [&str; 2] = [
    "Only the rule was saved",
    "The rest of the access is unchanged. The server is busy. Try again in a moment.",
];
const ALERT: &str = "[data-testid=access-panel] [data-testid=error-alert]";

/// How far apart the choices under "Which values may they save?" stand, one after the other: equal while "Any values" is chosen.
const CHOICE_GAPS: &str = "(() => { const tops = [...document.querySelectorAll('[data-testid=panel-save-scope] [role=radio]')].map(r => r.getBoundingClientRect().top); \
    return tops.slice(1).map((t, i) => Math.round(t - tops[i])); })()";

async fn left(a: &Admin, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let role = make_role(t, &token).await?;
    let done = async {
        limited_edit(t, &token, &role).await?;
        a.goto(&format!("/admin/roles/{role}")).await?;
        a.wait("[data-testid=permissions-table]").await?;
        let one = another_cell(a, t, &token, &role).await?;
        let two = said_in_the_panel(a).await?;
        let three = removed(a, t, &token, &role).await?;
        limited_edit(t, &token, &role).await?;
        a.goto(&format!("/admin/roles/{role}")).await?;
        a.wait("[data-testid=permissions-table]").await?;
        let four = removed_during_a_save(a, t, &token, &role).await?;
        Ok(format!("{one}; {two}; {three}; {four}"))
    }
    .await;
    t.call(Request::new("DELETE", &format!("/roles/{role}")).token(Some(&token)))
        .await;
    done
}

/// The role may edit the articles that are drafts: an allow and a row policy, made through the API.
async fn limited_edit(t: &Target, token: &str, role: &str) -> Result<(), String> {
    let cell = json!({"role": role, "collection": "articles", "privilege": "update"});
    let mut grant = cell.clone();
    grant["effect"] = json!("allow");
    let mut rule = cell;
    rule["name"] = json!("update-limits");
    rule["using"] = json!({"status": {"_eq": "draft"}});
    for (path, body) in [("/permissions", grant), ("/policies", rule)] {
        let made = t.call(Request::new("POST", path).token(Some(token)).body(body)).await;
        if !(200..300).contains(&made.status) {
            return Err(format!("{path} answered {}: {}", made.status, made.text));
        }
    }
    Ok(())
}

/// Open the panel of a cell and press Done with the grant held: the rule, when there is one, is saved by then.
async fn save_held(a: &Admin, cell: &str) -> Result<crate::driver::Holding, String> {
    choose(a, cell, 2).await?;
    a.wait("[data-testid=access-panel]").await?;
    let mut held = a.hold("/permissions").await?;
    a.click("[data-testid=panel-save]").await?;
    if !a.one_held(&mut held).await {
        return Err(format!("Done on {cell} sent no grant"));
    }
    Ok(held)
}

/// The panel is closed while its save runs and another cell is opened: the refusal is a message that names the first cell, and Done on the
/// second cell leaves the rule of the first one alone.
async fn another_cell(a: &Admin, t: &Target, token: &str, role: &str) -> Result<String, String> {
    let held = save_held(a, "articles-update").await?;
    a.click("[data-testid=panel-cancel]").await?;
    choose(a, "articles-delete", 2).await?;
    a.wait("[data-testid=access-panel]").await?;
    a.refuse(held, 503, BUSY).await;
    a.wait_toast(&format!("Edit Articles: {}", RULE_ONLY.join(". "))).await?;
    if a.count("[data-testid=access-panel]").await != 1 || a.count(ALERT).await != 0 {
        return Err("the refusal of the first cell closed the panel of the second one, or is said in it".into());
    }
    a.click("[data-testid=panel-save]").await?;
    level_is(a, "articles-delete", "all").await?;
    let (_, rule) = stored(t, token, role).await;
    if rule["using"] != json!({"status": {"_eq": "draft"}}) {
        return Err(format!("the rule of the first cell is now {rule}"));
    }
    Ok("the panel was closed while its save ran and another cell opened: the refusal was a message that names the first cell, and Done on the second one left the rule of the first as it was".into())
}

/// The panel stays open: it says which part was saved, and the next Done saves the rest.
async fn said_in_the_panel(a: &Admin) -> Result<String, String> {
    let held = save_held(a, "articles-update").await?;
    a.refuse(held, 503, BUSY).await;
    a.wait(ALERT).await?;
    let said = a.text(ALERT).await?;
    let lines: Vec<&str> = said.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines != RULE_ONLY {
        return Err(format!("the panel says {said:?}"));
    }
    let summary = a.text("[data-testid=panel-summary]").await?;
    if !summary.contains("Reviewer 106 can edit articles where Status is “Draft”.") {
        return Err(format!("the sentence at the bottom says {summary:?}"));
    }
    for (w, h) in [(1440, 900), (390, 844)] {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        let gaps: Vec<i64> = a.eval(CHOICE_GAPS).await?;
        if gaps.len() != 2 || gaps[0] != gaps[1] {
            return Err(format!("the choices of what may be saved are {gaps:?} px apart at {w} px"));
        }
    }
    let dir = crate::shots::review_dir(1350).await?;
    shoot(a, &dir, "only-the-rule-saved").await?;
    a.resize(1280, 800).await?;
    a.click("[data-testid=panel-save]").await?;
    a.wait_toast("Access saved").await?;
    a.wait_until("the panel to close", "!document.querySelector('[data-testid=access-panel]')").await?;
    Ok("a grant refused after its rule was said in the panel as such, and the next Done saved it".into())
}

/// Remove access closes the panel at once and still takes the grant and its rule away.
async fn removed(a: &Admin, t: &Target, token: &str, role: &str) -> Result<String, String> {
    choose(a, "articles-update", 2).await?;
    a.click("[data-testid=panel-remove]").await?;
    level_is(a, "articles-update", "no").await?;
    let (grant, rule): (Value, Value) = gone(t, token, role).await;
    if !grant.is_null() || !rule.is_null() {
        return Err(format!("Remove access left the grant {grant} and the rule {rule}"));
    }
    Ok("Remove access took the grant and its rule away".into())
}

/// Remove access pressed while Done is still saving: the save ends first, then the access goes, with its rule.
async fn removed_during_a_save(a: &Admin, t: &Target, token: &str, role: &str) -> Result<String, String> {
    let held = save_held(a, "articles-update").await?;
    a.click("[data-testid=panel-remove]").await?;
    a.let_go(held).await;
    a.wait_toast("Access saved").await?;
    level_is(a, "articles-update", "no").await?;
    let (grant, rule) = gone(t, token, role).await;
    if !grant.is_null() || !rule.is_null() {
        return Err(format!("Remove access during a save left the grant {grant} and the rule {rule}"));
    }
    Ok("Remove access pressed during a save took both away once the save had ended".into())
}
