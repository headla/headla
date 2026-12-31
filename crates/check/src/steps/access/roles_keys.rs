//! What the Roles page steps share (issue #106): choosing a level from
//! the menu of a cell, a role made through the API, and the grant and policy the API holds for a cell.

use crate::driver::Admin;
use crate::target::{Request, Target};
use serde_json::{json, Value};

/// Open the menu of a cell from the keyboard and choose the entry `downs` below the first one.
pub(super) async fn choose(a: &Admin, cell: &str, downs: usize) -> Result<(), String> {
    a.eval::<bool>(&format!(
        "(document.querySelector('[data-testid=grant-{cell}]').focus(), true)"
    ))
    .await?;
    a.press("Enter").await?;
    a.wait(&format!("[data-testid=level-{cell}-list]")).await?;
    for _ in 0..downs {
        a.press("ArrowDown").await?;
    }
    a.press("Enter").await
}

pub(super) async fn level_is(a: &Admin, cell: &str, level: &str) -> Result<(), String> {
    a.wait_until(
        &format!("{cell} to be {level}"),
        &format!(
            "document.querySelector('[data-testid=level-{cell}]')?.dataset.level === '{level}'"
        ),
    )
    .await
}

/// A role made through the API; returns its id.
pub(super) async fn make_role(t: &Target, token: &str) -> Result<String, String> {
    let made = t
        .call(
            Request::new("POST", "/roles")
                .token(Some(token))
                .body(json!({"name": "Reviewer 106"})),
        )
        .await;
    let id = made.data()["id"].as_str().unwrap_or("").to_string();
    if id.is_empty() {
        return Err(format!("could not make a role: {}", made.text));
    }
    Ok(id)
}

/// The grant and the policy the API holds for the role's edit of articles.
pub(super) async fn stored(t: &Target, token: &str, role: &str) -> (Value, Value) {
    let (grants, policies) = read_both(t, token).await;
    (pick(grants.data(), role), pick(policies.data(), role))
}

/// Like `stored`, but a read that did not answer 2xx with a list is an error, not a missing rule.
pub(super) async fn try_stored(t: &Target, token: &str, role: &str) -> Result<(Value, Value), String> {
    let (grants, policies) = read_both(t, token).await;
    for (path, got) in [("/permissions", &grants), ("/policies", &policies)] {
        if !(200..300).contains(&got.status) {
            return Err(format!("GET {path}: status {} {}", got.status, got.text));
        }
        if !got.data().is_array() {
            return Err(format!("GET {path}: answer 2xx without a list (cut off or empty body)"));
        }
    }
    Ok((pick(grants.data(), role), pick(policies.data(), role)))
}

async fn read_both(t: &Target, token: &str) -> (crate::target::Response, crate::target::Response) {
    let grants = t.call(Request::new("GET", "/permissions").token(Some(token))).await;
    let policies = t.call(Request::new("GET", "/policies").token(Some(token))).await;
    (grants, policies)
}

fn pick(all: &Value, role: &str) -> Value {
    all.as_array()
        .and_then(|l| {
            l.iter().find(|g| g["role"] == role && g["collection"] == "articles" && g["privilege"] == "update")
        })
        .cloned()
        .unwrap_or(Value::Null)
}

/// In the side panel: choose "Some fields", tick the field `views` and move to the Done button, all from the keyboard.
pub(super) async fn pick_views(a: &Admin) -> Result<(), String> {
    a.tab_to("panel-fields-all", 80).await?;
    a.press("ArrowRight").await?;
    a.wait("[data-testid=panel-field-list]").await?;
    a.tab_to("panel-field-views", 20).await?;
    a.press("Space").await?;
    a.tab_to("panel-save", 60).await
}

#[cfg(test)]
#[path = "roles_keys_tests.rs"]
mod tests;
