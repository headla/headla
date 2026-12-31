//! What the tests of hidden fields share (issues #1377 and #1429): a request asked with one name and another, and a person whose role holds
//! only some columns of the authors.

use super::api::ok;
use super::{access_token, send, Answer, Services};
use serde_json::{json, Value};

/// The answer to `method` at `uri` with `name` in the place of each `{}` of the address and the body.
pub async fn asked(
    s: &Services,
    who: Option<&str>,
    (method, uri, body): (&str, &str, &str),
    name: &str,
) -> Answer {
    let sent = |text: &str| text.replace("{}", name);
    let encoded = sent(uri).replace('"', "%22").replace('{', "%7B");
    let encoded = encoded.replace('}', "%7D");
    let body = serde_json::from_str(&sent(body)).unwrap_or(Value::Null);
    send(s, method, &encoded, who, body).await
}

/// The token of a new person who reads what the public reads and whose one role holds `grants`: a privilege on the authors, and its columns.
pub async fn clerk(s: &Services, admin: &str, grants: &[(&str, &[&str])]) -> String {
    let role = ok(s, "POST", "/roles", admin, json!({"name": "Clerks"})).await["id"].clone();
    for (privilege, columns) in grants {
        let grant = json!({"role": role, "collection": "authors", "privilege": privilege, "columns": columns});
        ok(s, "POST", "/permissions", admin, grant).await;
    }
    let (email, pw) = ("clerk-1377@example.com", "a clerk of the authors 1377");
    let new = json!({"email": email, "password": pw, "roles": [role]});
    ok(s, "POST", "/users", admin, new).await;
    access_token(s, email, pw).await
}
