//! The requests of the guide to permissions, sent to a server as the page writes them, and what its answers have to hold.

use super::common::api::ok;
use super::common::{code, send, Answer, Services};
use super::page::{parts, recipe, requests};
use serde_json::{json, Value};

/// The requests that take more than the right to change *Roles & permissions*, as the start of the page says.
const MORE_THAN_ROLES: [&str; 2] = ["/collections", "/tokens"];

/// Does the answer `made` hold everything that was `sent`? The server leaves a member it does not know out without a word.
fn holds(made: &Value, sent: &Value) -> bool {
    match (made, sent) {
        (Value::Object(made), Value::Object(sent)) => sent
            .iter()
            .all(|(key, value)| made.get(key).is_some_and(|m| holds(m, value))),
        (Value::Array(made), Value::Array(sent)) if made.iter().any(Value::is_object) => {
            sent.iter().all(|s| made.iter().any(|m| holds(m, s)))
        }
        // A choice sent as its value alone is answered with its text beside it.
        (Value::Object(made), Value::String(_)) => made.get("value") == Some(sent),
        _ => made == sent,
    }
}

/// Sends the requests of `text` as the administrator, or as `manager` when one is given: those that take more are refused to the
/// manager first and then sent as the administrator. Each has to succeed. `ROLE_ID` and `POLICY_ID` stand for the ids in the answers
/// that made the last role and the last access policy, as the page says. Returns the id of the role ("" when none was made).
pub async fn follow(s: &Services, admin: &str, manager: Option<&str>, text: &str) -> String {
    let (mut role, mut policy) = (String::new(), String::new());
    let public = public_role(s, admin).await;
    let all = requests(text);
    assert!(!all.is_empty(), "no request in {text}");
    for (method, path, body) in all {
        let real = |t: &str| t.replace("ROLE_ID", &role).replace("POLICY_ID", &policy);
        let mut body: Value =
            serde_json::from_str(&real(&body)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut sender = manager.unwrap_or(admin);
        if manager.is_some() && MORE_THAN_ROLES.contains(&path.as_str()) {
            let answer = send(s, &method, &path, manager, body.clone()).await;
            refused(&answer, &format!("{method} {path} to a manager of roles"));
            sender = admin;
        }
        let mut made = ok(s, &method, &real(&path), sender, body.clone()).await;
        if path == "/collections" {
            let fields = format!("/fields/{}", made["collection"].as_str().unwrap());
            made["fields"] = ok(s, "GET", &fields, admin, Value::Null).await;
        }
        // The public role is named by its key, and the answer has its id.
        if body["role"] == "anon" {
            body["role"] = public.clone();
        }
        // A request with no body (attach or detach) sends nothing that the answer has to hold.
        assert!(
            body.is_null() || holds(&made, &body),
            "{method} {path}: sent {body}, got {made}"
        );
        let id = made["id"].as_str().unwrap_or_default().to_string();
        match (method.as_str(), path.as_str()) {
            ("POST", "/roles") => role = id,
            ("POST", "/access-policies") => policy = id,
            _ => {}
        }
    }
    role
}

/// The id of the public role, which the page names by its key.
async fn public_role(s: &Services, admin: &str) -> Value {
    let roles = ok(s, "GET", "/roles", admin, Value::Null).await;
    let public = roles.as_array().into_iter().flatten();
    let mut public = public.filter(|r| r["key"] == "anon");
    public.next().expect("the public role")["id"].clone()
}

/// Follows the shared start of the recipes and then the recipe that names `test`; returns the id of its role.
pub async fn set_up(s: &Services, admin: &str, test: &str) -> String {
    follow(s, admin, None, &parts()[0].1).await;
    follow(s, admin, None, &recipe(test)).await
}

/// The refusal the page promises: `403 PERMISSION_DENIED`.
pub fn refused(a: &Answer, what: &str) {
    let said = (a.status, code(a));
    assert_eq!(
        said,
        (403, json!("PERMISSION_DENIED")),
        "{what}: {}",
        a.body
    );
}
