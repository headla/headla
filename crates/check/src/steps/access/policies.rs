//! Access policies on a role (issue #1368): the admin makes a policy that lets read the uploaded files, which the public may not, and
//! attaches it to a new role; a member of the role reads the files. A second policy with a deny is attached: the same member is refused,
//! and the policy cannot be deleted meanwhile. Detached again, the member reads again. Only the API is called: no screen shows a policy yet.
//!
//! The closest step is `role-based-on` (`based_on.rs`), whose member gains the grants of a base; it cannot be extended, because a deny on
//! the demo author role would refuse the author in the other steps. What the step makes is removed at the end and before it starts
//! (`clean::around`), so a killed run fails no later one.

use super::based_on::expect;
use crate::clean::{self, Names};
use crate::steps::auth::accounts::{api_login, make_user, PASSWORD};
use crate::target::Target;
use serde_json::{json, Value};

crate::steps::auto_step!("role-policies", 573, |c, r| {
    let began = std::time::Instant::now();
    let fails = match c.target.admin_token().await {
        Ok(admin) => {
            let checks = async { checks(c.target, &admin).await.err().into_iter().collect() };
            clean::around(c.target, &admin, NAMES, checks).await
        }
        Err(e) => vec![e],
    };
    let detail = if fails.is_empty() { PASSED.into() } else { fails.join("; ") };
    r.record_timed("role-policies", fails.is_empty(), detail, began.elapsed());
});

const PASSED: &str = "a member reads the files once a policy that allows it is attached to the role, is refused with the same token while a second policy denies it, which cannot be deleted meanwhile, and reads again once that one is detached";
const EMAIL: &str = "policy-member@example.com";
const ROLE: &str = "Policy members";
const OPEN: &str = "File readers";
const BARRED: &str = "No files";
const NAMES: Names<'static> = Names {
    users: &[EMAIL],
    roles: &[ROLE],
    policies: &[OPEN, BARRED],
    ..Names::NONE
};

/// The id of a new thing at `path`.
pub(super) async fn made(t: &Target, admin: &str, path: &str, body: Value) -> Result<String, String> {
    let made = expect(t, admin, ("POST", path, body), 200).await?;
    let id = made["id"].as_str().map(String::from);
    id.ok_or_else(|| format!("what was made at {path} has no id: {made}"))
}

/// A new policy with one grant to read the files, `allow` or `deny`; its id.
pub(super) async fn policy(t: &Target, admin: &str, name: &str, effect: &str) -> Result<String, String> {
    let id = made(t, admin, "/access-policies", json!({"name": name})).await?;
    let grant = json!({"role": id, "collection": "files", "privilege": "select", "effect": effect});
    expect(t, admin, ("POST", "/permissions", grant), 200).await?;
    Ok(id)
}

async fn checks(t: &Target, admin: &str) -> Result<(), String> {
    let open = policy(t, admin, OPEN, "allow").await?;
    let barred = policy(t, admin, BARRED, "deny").await?;
    let role = made(t, admin, "/roles", json!({"name": ROLE})).await?;
    make_user(t, admin, EMAIL, &[&role]).await?;
    let (member, _) = api_login(t, EMAIL, PASSWORD).await?;
    let link = |policy: &str| format!("/roles/{role}/access-policies/{policy}");
    let reads = |want: u16| expect(t, &member, ("GET", "/files", Value::Null), want);
    reads(403).await?;
    let shown = expect(t, admin, ("PUT", &link(&open), Value::Null), 200).await?;
    if shown["access_policies"] != json!([open]) {
        return Err(format!("the role shows the policies {}", shown["access_policies"]));
    }
    reads(200).await?;
    expect(t, admin, ("PUT", &link(&barred), Value::Null), 200).await?;
    reads(403).await?;
    let one = format!("/access-policies/{barred}");
    expect(t, admin, ("DELETE", &one, Value::Null), 409).await?;
    reads(403).await?;
    expect(t, admin, ("DELETE", &link(&barred), Value::Null), 204).await?;
    reads(200).await.map(|_| ())
}
