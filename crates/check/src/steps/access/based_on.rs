//! A role based on another role (issue #1198): the admin makes a role based on the demo author role, a member of it signs in and reads
//! what an author reads and the public does not (the uploaded files); the author role cannot be deleted meanwhile; the admin clears
//! the base, and the same read with the same token is refused. Only the API is called: no screen shows a base yet.
//!
//! The closest step is `role-uuids` (`role_uuids.rs`), which makes and changes a role through the API; it cannot be extended, because it
//! proves the ids and keys of roles, and nobody signs in there. What the step makes is removed at the end and before it starts
//! (`clean::around`), so a killed run fails no later one.

use crate::clean::{self, Names};
use crate::steps::auth::accounts::{api_login, make_user, PASSWORD};
use crate::target::{Request, Target};
use headla::libs::core::demo::AUTHOR_ROLE_ID;
use serde_json::{json, Value};
use std::time::Instant;

crate::steps::auto_step!("role-based-on", 573, |c, r| {
    let began = Instant::now();
    let (ok, detail) = match prove(c.target).await {
        Ok(d) => (true, d),
        Err(e) => (false, e),
    };
    r.record_timed("role-based-on", ok, detail, began.elapsed());
});

const EMAIL: &str = "based-on-author@example.com";
const ROLE: &str = "Lead author";
const NAMES: Names<'static> = Names { users: &[EMAIL], roles: &[ROLE], ..Names::NONE };

async fn prove(t: &Target) -> Result<String, String> {
    let admin = t.admin_token().await?;
    let checks = async { checks(t, &admin).await.err().into_iter().collect() };
    let fails = clean::around(t, &admin, NAMES, checks).await;
    if fails.is_empty() {
        return Ok("a member of a role based on the author reads the files as an author does, the author role cannot be deleted \
                   meanwhile, and once the base is cleared the next read with the same token is refused"
            .into());
    }
    Err(fails.join("; "))
}

/// The answer to `method path` as `token` has the status `want`; its data.
pub(super) async fn expect(t: &Target, token: &str, (method, path, body): (&'static str, &str, Value), want: u16) -> Result<Value, String> {
    let r = t.call(Request::new(method, path).token(Some(token)).body(body)).await;
    if r.status != want {
        return Err(format!("{method} {path}: {} and not {want}: {}", r.status, r.text));
    }
    Ok(r.data().clone())
}

async fn checks(t: &Target, admin: &str) -> Result<(), String> {
    let made = expect(t, admin, ("POST", "/roles", json!({"name": ROLE, "based_on": "author"})), 200).await?;
    if made["based_on"] != AUTHOR_ROLE_ID {
        return Err(format!("the new role is shown with the base {}", made["based_on"]));
    }
    let role = made["id"].as_str().ok_or("the new role has no id")?;
    make_user(t, admin, EMAIL, &[role]).await?;
    let (member, _) = api_login(t, EMAIL, PASSWORD).await?;
    let read = ("GET", "/files", Value::Null);
    expect(t, &member, read.clone(), 200).await?;
    expect(t, admin, ("DELETE", "/roles/author", Value::Null), 409).await?;
    let cleared = expect(t, admin, ("PATCH", &format!("/roles/{role}"), json!({"based_on": null})), 200).await?;
    if cleared.get("based_on").is_some() {
        return Err(format!("the role still shows the base {}", cleared["based_on"]));
    }
    expect(t, &member, read, 403).await.map(|_| ())
}
