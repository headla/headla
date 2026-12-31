//! Deny beats allow: the editor also gets a role that denies delete on articles.

use super::{caller, direct, user_id, Proof};
use headla::libs::core::AUTHENTICATED_ROLE;
use crate::target::{Request, Target};
use headla::Started;
use serde_json::json;

/// Create the "No deletes" role with a deny grant and give it to the editor.
/// Returns (role id, grant status, assign status).
async fn setup(t: &Target, admin: Option<&str>, editor_id: &str) -> (String, u16, u16) {
    let role = t
        .call(
            Request::new("POST", "/roles")
                .token(admin)
                .body(json!({"name": "No deletes", "description": "check"})),
        )
        .await;
    let role_id = role.data()["id"].as_str().unwrap_or("").to_string();
    let grant =
        json!({"role": role_id, "collection": "articles", "privilege": "delete", "effect": "deny"});
    let deny = t
        .call(
            Request::new("POST", "/permissions")
                .token(admin)
                .body(grant),
        )
        .await;
    let roles = json!({"roles": ["editor", role_id]});
    let assign = t
        .call(
            Request::new("PATCH", &format!("/users/{editor_id}"))
                .token(admin)
                .body(roles),
        )
        .await;
    (role_id, deny.status, assign.status)
}

async fn teardown(t: &Target, admin: Option<&str>, editor_id: &str, role_id: &str) {
    let roles = json!({"roles": ["editor"]});
    let _ = t
        .call(
            Request::new("PATCH", &format!("/users/{editor_id}"))
                .token(admin)
                .body(roles),
        )
        .await;
    let _ = t
        .call(Request::new("DELETE", &format!("/roles/{role_id}")).token(admin))
        .await;
}

pub(super) async fn deny_beats_allow(t: &Target, local: &Started, admin: &str, p: &mut Proof) {
    let admin = Some(admin);
    let editor_id = user_id(local, "editor@example.com").await;
    let (role_id, deny, assign) = setup(t, admin, &editor_id).await;
    let editor = t.login("editor@example.com", crate::password::demo()).await;
    let removed = t
        .call(Request::new("DELETE", "/items/articles/5").token(editor.as_deref()))
        .await;
    let update = Request::new("PATCH", "/items/articles/5")
        .token(editor.as_deref())
        .body(json!({"views": 78}));
    let updated = t.call(update).await;
    // The deny is also a RESTRICTIVE policy in PostgreSQL.
    let editor_role = super::role_id(local, "editor").await;
    let as_editor = caller(&editor_id, &[AUTHENTICATED_ROLE, &editor_role, &role_id]);
    let direct_delete = direct(
        local,
        &as_editor,
        "DELETE FROM articles WHERE id = 5",
        false,
    )
    .await;
    p.check(
        deny == 200 && assign == 200 && removed.status == 403 && updated.status == 200 && direct_delete == Ok(0),
        "deny beats allow (editor + \"No deletes\": DELETE 403 via the API and 0 rows by direct SQL, PATCH still 200)".into(),
        format!(
            "deny vs allow: grant {deny}, assign {assign}, delete {}, update {}, direct delete {direct_delete:?}",
            removed.status, updated.status
        ),
    );
    teardown(t, admin, &editor_id, &role_id).await;
}
