//! Roles are identified by a UUID (issue #282): a role made through the API gets a random UUID version 4 id (issue #450), its key finds it, a rename of its
//! label and key keeps its grants and members, the built-in roles keep their keys, and the model export holds the ids. Only the API is called.

use crate::target::{Request, Response, Target};
use headla::libs::core::{is_uuid, ANON_ROLE};
use serde_json::json;
use std::time::Instant;

// The step of this file: it carries its own `run`, so no list names it.
crate::steps::auto_step!("role-uuids", 572, |c, r| {
    let began = Instant::now();
    let (ok, detail) = prove(c.target).await;
    r.record_timed("role-uuids", ok, detail, began.elapsed());
});

/// A random UUID version 4: the canonical form with the version digit 4 and the variant digit 8, 9, a or b.
fn is_v4(id: &str) -> bool {
    is_uuid(id) && id.as_bytes()[14] == b'4' && b"89ab".contains(&id.as_bytes()[19])
}

/// The proofs, passed and failed, with the status of the answer each one looked at.
#[derive(Default)]
struct Proofs {
    passed: Vec<String>,
    failed: Vec<String>,
}

impl Proofs {
    fn check(&mut self, ok: bool, what: &str, seen: &Response) {
        let line = format!("{what} (status {})", seen.status);
        if ok {
            self.passed.push(line);
        } else {
            self.failed.push(line);
        }
    }
}

async fn prove(t: &Target) -> (bool, String) {
    let Some(admin) = t.login("admin@example.com", crate::password::demo()).await else {
        return (false, "could not sign in as the administrator".into());
    };
    let admin = Some(admin.as_str());
    let mut p = Proofs::default();
    let editor = editor_user(t, admin).await;
    let (id, other) = keyed_and_renamed(t, admin, &editor, &mut p).await;
    refusals(t, admin, &id, &mut p).await;
    export_ids(t, admin, &id, &mut p).await;
    restore(t, admin, &editor, &id, &other).await;
    let ok = p.failed.is_empty();
    let detail = if ok { p.passed.join("; ") } else { p.failed.join("; ") };
    (ok, detail)
}

/// Make a role, give it a key, a grant and a member, then rename its label and key. Returns the ids of the role and of a second one.
async fn keyed_and_renamed(t: &Target, admin: Option<&str>, editor: &str, p: &mut Proofs) -> (String, String) {
    let made = t
        .call(Request::new("POST", "/roles").token(admin).body(json!({"name": "UUID reviewer"})))
        .await;
    let id = made.data()["id"].as_str().unwrap_or("").to_string();
    p.check(made.status == 200 && is_v4(&id), "a new role gets a random UUID version 4 id", &made);
    let keyed = t
        .call(Request::new("PATCH", &format!("/roles/{id}")).token(admin).body(json!({"key": "uuid-reviewer"})))
        .await;
    p.check(keyed.status == 200, "a key is set on the role", &keyed);
    let by_key = t.call(Request::new("GET", "/roles/uuid-reviewer").token(admin)).await;
    p.check(by_key.data()["id"] == id.as_str(), "the key finds the role, and the answer shows its id", &by_key);
    let grant = json!({"role": "uuid-reviewer", "collection": "articles", "privilege": "select", "effect": "allow"});
    let granted = t.call(Request::new("POST", "/permissions").token(admin).body(grant)).await;
    p.check(granted.data()["role"] == id.as_str(), "a grant named by the key holds the role's id", &granted);
    let member = t
        .call(Request::new("PATCH", &format!("/users/{editor}")).token(admin).body(json!({"roles": ["editor", "uuid-reviewer"]})))
        .await;
    p.check(member.status == 200, "a member is added by the key", &member);
    let renamed = t
        .call(Request::new("PATCH", &format!("/roles/{id}")).token(admin).body(json!({"name": "Content reviewer", "key": "content-reviewer"})))
        .await;
    p.check(renamed.status == 200, "the label and the key of the role are renamed", &renamed);
    let after = t.call(Request::new("GET", "/roles/content-reviewer").token(admin)).await;
    let member_after = after.data()["users"].as_array().is_some_and(|u| u.iter().any(|x| x.as_str() == Some(editor)));
    p.check(after.data()["id"] == id.as_str() && member_after, "the id and the member stay after the rename", &after);
    let kept = t.call(Request::new("GET", "/permissions").token(admin)).await;
    let still = kept.data().as_array().is_some_and(|g| g.iter().any(|x| x["role"] == id.as_str() && x["collection"] == "articles"));
    p.check(still, "the grant still holds the role's id after the rename", &kept);
    let old = t.call(Request::new("GET", "/roles/uuid-reviewer").token(admin)).await;
    p.check(old.status != 200, "the old key no longer finds the role", &old);
    let other = t.call(Request::new("POST", "/roles").token(admin).body(json!({"name": "Another reviewer"}))).await;
    (id, other.data()["id"].as_str().unwrap_or("").to_string())
}

/// A built-in role keeps its key, and a key another role holds is refused.
async fn refusals(t: &Target, admin: Option<&str>, id: &str, p: &mut Proofs) {
    let built_in = t
        .call(Request::new("PATCH", &format!("/roles/{ANON_ROLE}")).token(admin).body(json!({"key": "visitor"})))
        .await;
    p.check(built_in.status == 400, "a built-in role keeps its key", &built_in);
    let clash = t
        .call(Request::new("PATCH", &format!("/roles/{id}")).token(admin).body(json!({"key": "anon"})))
        .await;
    p.check(clash.status == 400 || clash.status == 409, "a key of a built-in role is refused for another role", &clash);
}

/// The model export names the roles and their grants by UUID, and the renamed role keeps its id there.
async fn export_ids(t: &Target, admin: Option<&str>, id: &str, p: &mut Proofs) {
    let export = t.call(Request::new("GET", "/model/export").token(admin)).await;
    let roles = export.data()["roles"].as_array().cloned().unwrap_or_default();
    let grants = export.data()["grants"].as_array().cloned().unwrap_or_default();
    let ids_ok = roles.iter().all(|x| x["id"].as_str().is_some_and(is_uuid))
        && grants.iter().all(|x| x["role"].as_str().is_some_and(is_uuid));
    let renamed = roles.iter().any(|x| x["id"] == id && x["key"] == "content-reviewer");
    p.check(export.status == 200 && ids_ok && renamed, "the model export holds the UUIDs of the roles and grants", &export);
}

/// Put the editor back on the demo role and remove the roles the step made.
async fn restore(t: &Target, admin: Option<&str>, editor: &str, id: &str, other: &str) {
    let _ = t.call(Request::new("PATCH", &format!("/users/{editor}")).token(admin).body(json!({"roles": ["editor"]}))).await;
    for role in [id, other] {
        let _ = t.call(Request::new("DELETE", &format!("/roles/{role}")).token(admin)).await;
    }
}

/// The id of the demo editor.
async fn editor_user(t: &Target, admin: Option<&str>) -> String {
    let users = t.call(Request::new("GET", "/users").token(admin)).await;
    users
        .data()
        .as_array()
        .and_then(|u| u.iter().find(|x| x["email"] == "editor@example.com"))
        .and_then(|x| x["id"].as_str())
        .unwrap_or("")
        .to_string()
}
