//! The Policies page (issue #1328): a policy is made in the dialog, opens on a page with one tab and the note that it gives nothing by
//! itself, gets "All" on one cell and "No" on another from the same Access table a role has (the API holds the grants of the policy's id),
//! is renamed from the menu of the header, and is deleted. Nothing is cut off at 360 px and the page does not scroll sideways; the
//! pictures (light and dark, 1440 and 390 px) are taken when the run names a folder for them.

use super::roles_keys::{choose, level_is, pick_views};
use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::Value;

crate::steps::auto_step!("policies-page", 275, |c, r| {
    if let Some(admin) = c.admin {
        policies_page(admin, c.target, r).await;
    }
});

/// How many texts of the page are cut off (an ellipsis or text wider than its box), and how far the page scrolls sideways.
const CUT_OFF: &str = "(() => { const cut = [...document.querySelectorAll('main th, main td, main button, main [data-testid=page-title], main .badge, main .dt-cell, main .dt-cell > span, main .dt-label')].filter(e => e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflow !== 'visible'); \
  return { cut: cut.length, which: cut.map(e => e.tagName + '.' + e.className + ': ' + e.innerText.slice(0, 40)), sideways: document.documentElement.scrollWidth - innerWidth }; })()";

/// Take the picture `name` of the page, in the light and then the dark theme, when the run asks for it. The theme the page had is put back.
async fn picture(a: &Admin, name: &str, w: u32) -> Result<(), String> {
    let before: String = a.eval("document.documentElement.getAttribute('data-theme') || ''").await?;
    for theme in ["light", "dark"] {
        if let Some(file) = crate::env::review_shot(&format!("policies-{name}-{theme}-{w}")) {
            a.eval::<bool>(&format!("(document.documentElement.setAttribute('data-theme', '{theme}'), true)")).await?;
            a.mouse_away().await?;
            a.settled().await?;
            a.screenshot(&file).await?;
        }
    }
    let put_back = if before.is_empty() { "removeAttribute('data-theme')".to_string() } else { format!("setAttribute('data-theme', {before:?})") };
    a.eval::<bool>(&format!("(document.documentElement.{put_back}, true)")).await?;
    Ok(())
}

/// The page at 1440, 390 and 360 px: a picture at the first two, no cut-off text and no sideways scroll at every one.
async fn sizes(a: &Admin, what: &str, shot: &str) -> Result<(), String> {
    for w in [1440u32, 390, 360] {
        a.resize(w, 844).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        a.settled().await?;
        let seen: Value = a.eval(CUT_OFF).await?;
        if seen["cut"] != 0 || seen["sideways"].as_i64().unwrap_or(1) > 0 {
            return Err(format!("{what} at {w}px: {seen}"));
        }
        if w != 360 {
            picture(a, shot, w).await?;
        }
    }
    a.resize(1280, 800).await
}

/// Make a policy in the dialog; the page of the policy opens with its one tab and its note.
async fn make(a: &Admin) -> Result<String, String> {
    a.goto("/admin/policies").await?;
    a.wait("[data-testid=new-policy]").await?;
    a.click("[data-testid=new-policy]").await?;
    a.wait("[data-testid=policy-modal]").await?;
    a.type_into("[data-testid=policy-name]", "Reviewing 1328").await?;
    a.type_into("[data-testid=policy-description]", "Reads the articles").await?;
    a.click("[data-testid=policy-save]").await?;
    a.wait("[data-testid=policy-page]").await?;
    a.wait("[data-testid=permissions-table]").await?;
    let tabs = a.count("[data-testid=policy-page] [role=tab]").await;
    let page: String = a.text("main").await?;
    let note: String = a.text("[data-testid=policy-note]").await?;
    let bad = tabs != 1
        || page.contains("Two-factor")
        || a.count("[data-testid=tab-members]").await != 0
        || note != "Gives nothing until it is attached to a role.";
    if bad {
        return Err(format!("{tabs} tabs; the note says {note:?}; the page mentions two-factor: {}", page.contains("Two-factor")));
    }
    Ok("a new policy opens on a page with one tab, no Members and no Two-factor, and the note that it gives nothing yet".into())
}

/// The id of the policy named `name`, read from the API.
async fn id_of(t: &Target, token: &str, name: &str) -> Result<String, String> {
    let all = t.call(Request::new("GET", "/access-policies").token(Some(token))).await;
    let found = all.data().as_array().and_then(|l| l.iter().find(|p| p["name"] == name)).cloned();
    match found.as_ref().and_then(|p| p["id"].as_str()) {
        Some(id) => Ok(id.to_string()),
        None => Err(format!("no policy named {name}: {}", all.text)),
    }
}

/// Set the add of articles to Some fields through the side panel: the panel speaks of "This policy", and Done saves it.
async fn some_fields(a: &Admin) -> Result<(), String> {
    choose(a, "articles-insert", 2).await?;
    a.wait("[data-testid=access-panel]").await?;
    let said: String = a.text("[data-testid=access-panel]").await?;
    if !said.contains("This policy") {
        return Err(format!("the side panel does not say \"This policy\": {said:?}"));
    }
    pick_views(a).await?;
    a.press("Enter").await?;
    a.wait_toast("Access saved").await?;
    level_is(a, "articles-insert", "some").await
}

/// One collection set to All for read and one to No for edit (made All first, so No is a change): the API holds exactly that, and
/// only for the id of the policy.
async fn levels(a: &Admin, t: &Target, token: &str, id: &str) -> Result<String, String> {
    choose(a, "articles-select", 1).await?;
    level_is(a, "articles-select", "all").await?;
    choose(a, "articles-update", 1).await?;
    level_is(a, "articles-update", "all").await?;
    choose(a, "articles-update", 0).await?;
    level_is(a, "articles-update", "no").await?;
    some_fields(a).await?;
    let held = t.call(Request::new("GET", &format!("/permissions?role={id}")).token(Some(token))).await;
    let mut shown: Vec<(String, String, bool, String)> = held
        .data()
        .as_array()
        .map(|l| {
            l.iter()
                .map(|g| (g["privilege"].to_string(), g["effect"].to_string(), g["columns"].is_array(), g["role"].to_string()))
                .collect()
        })
        .unwrap_or_default();
    shown.sort();
    let own = |p: &str, c: bool| (format!("{p:?}"), "\"allow\"".to_string(), c, format!("{id:?}"));
    if shown != [own("insert", true), own("select", false)] {
        return Err(format!("the policy {id} holds {shown:?}, not an allowed read and an allowed add of some fields, both on its own id"));
    }
    sizes(a, "the policy page", "page").await?;
    Ok("All for read, No for edit and Some fields for add from the table of the policy; the API holds both grants on the id of the policy".into())
}

/// Rename from the menu of the header; the title and the list follow.
async fn rename(a: &Admin) -> Result<String, String> {
    a.pick_from_menu("[data-testid=page-menu]", "[data-testid=policy-rename]").await?;
    a.wait("[data-testid=policy-modal]").await?;
    a.type_into("[data-testid=policy-name]", " renamed").await?;
    a.click("[data-testid=policy-save]").await?;
    a.wait_until("the new title", "document.querySelector('[data-testid=page-title]')?.innerText.trim() === 'Reviewing 1328 renamed'").await?;
    a.goto("/admin/policies").await?;
    a.wait("[data-testid^=policy-row-]").await?;
    let list: String = a.text("[data-testid=policy-cards]").await?;
    if !list.contains("Reviewing 1328 renamed") || !list.contains("Reads the articles") || !list.contains("Used by") || !list.contains("No roles") {
        return Err(format!("the list says {list:?}"));
    }
    sizes(a, "the list of policies", "list").await?;
    Ok("Rename from the header menu changes the title and the list (name, description and the roles that use it, no cut-off text at 360 px)".into())
}

/// Delete from the menu, after the question; the list no longer has the policy.
async fn delete(a: &Admin, t: &Target, token: &str, id: &str) -> Result<String, String> {
    a.click(&format!("[data-testid=policy-row-{id}]")).await?;
    a.wait("[data-testid=policy-page]").await?;
    a.pick_from_menu("[data-testid=page-menu]", "[data-testid=policy-delete-header]").await?;
    a.click("[data-testid=confirm-yes]").await?;
    a.wait("[data-testid=new-policy]").await?;
    let gone = id_of(t, token, "Reviewing 1328 renamed").await.is_err();
    if !gone {
        return Err("the policy is still there after the delete".into());
    }
    Ok("Delete asks first, then the policy and its list row are gone".into())
}

pub(crate) async fn policies_page(a: &Admin, t: &Target, r: &mut Report) {
    let checked: Result<String, String> = async {
        let token = t.admin_token().await?;
        let one = make(a).await?;
        let id = id_of(t, &token, "Reviewing 1328").await?;
        let result = async {
            let two = levels(a, t, &token, &id).await?;
            let three = rename(a).await?;
            let four = delete(a, t, &token, &id).await?;
            Ok(format!("{one}; {two}; {three}; {four}"))
        }
        .await;
        t.call(Request::new("DELETE", &format!("/access-policies/{id}")).token(Some(&token))).await;
        result
    }
    .await;
    match checked {
        Ok(d) => r.record("policies-page", true, d),
        Err(e) => r.record("policies-page", false, format!("{e} (at {})", a.path().await)),
    }
}
