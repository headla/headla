//! Issue #46: the permission grid. Set the cells of a row (All, No), set one to Blocked, and the
//! API then refuses that action for a user of the role. The table has five columns (issue #106).

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::json;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("permissions", 270)];

/// The state of one cell: "allow", "deny" or "" (not set).
fn effect(resource: &str, privilege: &str) -> String {
    format!(
        "(document.querySelector('[data-testid=level-{resource}-{privilege}]')?.dataset.effect ?? 'missing')"
    )
}

/// A role and a person who holds it, made through the API; returns the role's id.
async fn make_tester(t: &Target) -> Result<String, String> {
    let admin = t.admin().await;
    let token = admin.as_deref();
    let role = t
        .call(
            Request::new("POST", "/roles")
                .token(token)
                .body(json!({"name": "Tester"})),
        )
        .await;
    let id = role.data()["id"].as_str().unwrap_or("").to_string();
    let user = t
        .call(Request::new("POST", "/users").token(token).body(
            json!({"email": "tester@example.com", "password": "tester pass for tests 1", "roles": [id]}),
        ))
        .await;
    if id.is_empty() || user.status >= 300 {
        return Err(format!(
            "could not make a role and a user: {} {}",
            role.text, user.text
        ));
    }
    Ok(id)
}

/// Choose a level (`all`, `no`, `blocked`) for a cell of the articles row from its menu.
async fn set_level(a: &Admin, privilege: &str, level: &str) -> Result<(), String> {
    a.click(&format!("[data-testid=grant-articles-{privilege}]"))
        .await?;
    a.click(&format!("[data-testid=level-articles-{privilege}-{level}]"))
        .await
}

/// The table has the five columns and nothing else: no Preset column and no Columns button.
async fn five_columns(a: &Admin) -> Result<(), String> {
    let heads: Vec<String> = a
        .eval("[...document.querySelectorAll('[data-testid=permissions-table] thead th')].map(th => th.innerText.trim())")
        .await?;
    let extras: usize = a
        .count("[data-testid=permissions-table] [data-testid^=preset-], [data-testid=role-page] [data-testid=columns-menu]")
        .await;
    if heads != ["Area", "See", "Add", "Edit", "Delete"] || extras != 0 {
        return Err(format!(
            "the table has the columns {heads:?} and {extras} preset or Columns controls"
        ));
    }
    Ok(())
}

/// The cells set the row, one by one.
async fn levels(a: &Admin, role: &str) -> Result<(), String> {
    a.goto(&format!("/admin/roles/{role}")).await?;
    a.click("[data-testid=tab-permissions]").await?;
    a.wait("[data-testid=grant-articles-select]").await?;
    five_columns(a).await?;
    set_level(a, "select", "all").await?;
    a.wait_until(
        "See: All",
        &format!(
            "{} === 'allow' && {} === ''",
            effect("articles", "select"),
            effect("articles", "insert")
        ),
    )
    .await?;
    set_level(a, "insert", "all").await?;
    set_level(a, "update", "all").await?;
    a.wait_until(
        "See, Add and Edit: All",
        &format!(
            "{} === 'allow' && {} === 'allow' && {} === ''",
            effect("articles", "insert"),
            effect("articles", "update"),
            effect("articles", "delete")
        ),
    )
    .await?;
    a.wait("[data-testid=level-articles-insert][data-level=all]")
        .await?;
    set_level(a, "delete", "all").await?;
    a.wait_until(
        "Delete: All",
        &format!("{} === 'allow'", effect("articles", "delete")),
    )
    .await?;
    set_level(a, "select", "no").await?;
    set_level(a, "delete", "no").await?;
    a.wait_until(
        "See and Delete: No",
        &format!(
            "{} === '' && {} === ''",
            effect("articles", "select"),
            effect("articles", "delete")
        ),
    )
    .await?;
    set_level(a, "select", "all").await?;
    a.wait_until(
        "See: All again",
        &format!("{} === 'allow'", effect("articles", "select")),
    )
    .await
}

/// Open the Select cell and choose Blocked (a deny), with a label that says so.
async fn cycle_to_deny(a: &Admin) -> Result<String, String> {
    a.click("[data-testid=grant-articles-select]").await?;
    a.click("[data-testid=level-articles-select-blocked]")
        .await?;
    a.wait_until(
        "Deny",
        &format!("{} === 'deny'", effect("articles", "select")),
    )
    .await?;
    a.text_attr("[data-testid=grant-articles-select]", "aria-label")
        .await
}

/// The person holding the role is now refused.
async fn refused(t: &Target) -> Result<u16, String> {
    let token = t
        .login("tester@example.com", "tester pass for tests 1")
        .await;
    let read = t
        .call(Request::new("GET", "/items/articles").token(token.as_deref()))
        .await;
    if read.status != 403 {
        return Err(format!(
            "reading articles answered {} after Deny, not 403",
            read.status
        ));
    }
    Ok(read.status)
}

pub(crate) async fn permission_grid(a: &Admin, t: &Target, r: &mut Report) {
    let checked: Result<(String, u16, String), String> = async {
        let role = make_tester(t).await?;
        levels(a, &role).await?;
        let label = cycle_to_deny(a).await?;
        let status = refused(t).await?;
        let public = super::permissions_public::public_role(a, t).await?;
        Ok((label, status, public))
    }
    .await;
    match checked {
        Ok((label, status, public)) => r.record("permissions", true, format!("on a new role, the table had the five columns Collection, See, Add, Edit and Delete (no Preset column, no Columns button) and the cells All and No set the row; one click turned Allow into Deny (\"{label}\") and the API then answered {status} to that role's user; {public}")),
        Err(e) => r.record("permissions", false, format!("{e} (at {})", a.path().await)),
    }
}
