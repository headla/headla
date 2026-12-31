//! The address list of a role (issue #1272): the administrator sets a list that holds the address of a member, who gets in, then one that
//! does not, and the member gets a 403; an empty list lets them in again. The list shows in the answers, in its normal form. Only the API is
//! called. The role and its member are made here and removed on every path.
//!
//! The closest step is `role-admin-switch` (`role_admin_switch.rs`), another setting of a role that keeps its members out; it cannot be
//! extended: it is about the pages of the admin and is near the size limit.

use crate::steps::auth::accounts::{api_login, make_user, PASSWORD};
use crate::target::{Request, Response, Target};
use serde_json::{json, Value};
use std::time::Instant;

crate::steps::auto_step!("role-address-list", 573, |c, r| {
    let began = Instant::now();
    let said = run(c.target).await;
    r.record_timed("role-address-list", said.is_ok(), said.unwrap_or_else(|e| e), began.elapsed());
});

const MEMBER: &str = "address-list-1272@example.com";
/// Where the member's calls come from in the process of the server; a server at a URL sees the loopback address.
const FROM: &str = "203.0.113.7:4000";

async fn run(t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    let made = call(t, &token, "POST", "/roles", json!({"name": "Address list"})).await;
    let role = made.data()["id"].as_str().map(String::from).ok_or_else(|| format!("no role: {}", made.text))?;
    let path = format!("/roles/{role}");
    let user = make_user(t, &token, MEMBER, &[&role]).await;
    let result = match &user {
        Ok(_) => proofs(t, &token, &path).await,
        Err(e) => Err(e.clone()),
    };
    if let Ok(id) = user {
        call(t, &token, "DELETE", &format!("/users/{id}"), Value::Null).await;
    }
    call(t, &token, "DELETE", &path, Value::Null).await;
    result
}

async fn call(t: &Target, token: &str, method: &'static str, path: &str, body: Value) -> Response {
    t.call(Request::new(method, path).token(Some(token)).json(body)).await
}

async fn proofs(t: &Target, admin: &str, path: &str) -> Result<String, String> {
    let (member, _) = api_login(t, MEMBER, PASSWORD).await?;
    gets(t, &member, 200, "before any list").await?;
    let holds = json!(["203.0.113.7", "127.0.0.1", "::1"]);
    save(t, admin, path, holds, json!(["203.0.113.7/32", "127.0.0.1/32", "::1/128"])).await?;
    gets(t, &member, 200, "from an address the list holds").await?;
    save(t, admin, path, json!(["198.51.100.9/24"]), json!(["198.51.100.0/24"])).await?;
    gets(t, &member, 403, "from an address the list does not hold").await?;
    save(t, admin, path, json!([]), json!([])).await?;
    gets(t, &member, 200, "after the list was cleared").await?;
    Ok("a member gets in from an address the list holds, gets a 403 from another one, and gets in again once the list is cleared".into())
}

/// Save `list`; the answer and a new read show it as `shown`.
async fn save(t: &Target, admin: &str, path: &str, list: Value, shown: Value) -> Result<(), String> {
    let saved = call(t, admin, "PATCH", path, json!({"ip_allow": list})).await;
    let read = call(t, admin, "GET", path, Value::Null).await;
    if saved.status != 200 || saved.data()["ip_allow"] != shown || read.data()["ip_allow"] != shown {
        return Err(format!("the list {list} was answered with {} {} and reads {}", saved.status, saved.text, read.text));
    }
    Ok(())
}

/// The member asks who they are, and the answer has the status `want`.
async fn gets(t: &Target, member: &str, want: u16, when: &str) -> Result<(), String> {
    let me = t.call(Request::new("GET", "/users/me").token(Some(member)).sent_from(FROM)).await;
    if me.status != want {
        return Err(format!("{when} the member gets {} (wanted {want}): {}", me.status, me.text));
    }
    Ok(())
}
