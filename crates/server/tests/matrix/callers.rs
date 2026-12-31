//! The seven callers of the matrix: nobody, the three demo people, a person whose role has no grant, an API token of the author role, and
//! a member of a role that holds nothing but an attached access policy.

use super::{Kit, PASSWORD};
use crate::common::{send, sign_in};
use headla_testkit::{ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::{json, Value};

/// The callers, in the order of the table's columns.
pub const NAMES: [&str; 7] = [
    "visitor",
    "author",
    "editor",
    "administrator",
    "person without grants",
    "API token",
    "member through a policy",
];

/// What the access policy of the last caller allows.
const HELD: [(&str, &str); 3] = [
    ("articles", "select"),
    ("articles", "update"),
    ("headla:activity", "select"),
];

/// Someone who signs in: their address, password and present session.
#[derive(Clone, Default)]
pub struct Account {
    pub email: String,
    pub password: String,
    pub access: String,
    pub refresh: String,
}

/// One caller.
pub struct Caller {
    pub name: &'static str,
    /// The role of a person; none for the visitor and the token, who are no person.
    pub role: Option<String>,
    pub credential: Option<String>,
    pub password: String,
}

/// Sign the person with this address and password in.
pub async fn signed(kit: &Kit<'_>, email: &str, password: &str) -> Account {
    let session = sign_in(&kit.s, email, password, crate::common::FIREFOX).await;
    Account {
        email: email.into(),
        password: password.into(),
        access: session.access,
        refresh: session.refresh,
    }
}

/// The callers in the order of [`NAMES`].
pub async fn all(kit: &Kit<'_>) -> Vec<Caller> {
    let bare = kit.made("/roles", json!({"name": "No grants"})).await;
    let token = json!({"name": "Matrix", "role": "author"});
    let token = kit.answer("/tokens", token).await["secret"]
        .as_str()
        .map(String::from);
    let holder = through_a_policy(kit).await;
    let demo = |name: &str| (format!("{name}@example.com"), Some(name.to_string()));
    let none = || (String::new(), None);
    let people = [
        (none(), "", None),
        (demo("author"), AUTHOR_PW, None),
        (demo("editor"), EDITOR_PW, None),
        (
            (
                "admin@example.com".to_string(),
                Some("administrator".into()),
            ),
            ADMIN_PW,
            None,
        ),
        (("bare@example.com".into(), Some(bare)), PASSWORD, None),
        (none(), "", token),
        (("holder@example.com".into(), Some(holder)), PASSWORD, None),
    ];
    let mut out = vec![];
    for (name, ((email, role), password, credential)) in NAMES.into_iter().zip(people) {
        if password == PASSWORD {
            kit.person(&email, role.as_deref()).await;
        }
        let session = match role {
            Some(_) => Some(signed(kit, &email, password).await.access),
            None => credential,
        };
        out.push(Caller {
            name,
            role,
            credential: session,
            password: password.into(),
        });
    }
    out
}

/// A role without a grant of its own and an access policy attached to it, which holds [`HELD`].
async fn through_a_policy(kit: &Kit<'_>) -> String {
    let role = kit.made("/roles", json!({"name": "Policy only"})).await;
    let policy = json!({"name": "Matrix rights"});
    let policy = kit.made("/access-policies", policy).await;
    for (collection, privilege) in HELD {
        let grant = json!({"role": policy, "collection": collection, "privilege": privilege, "effect": "allow"});
        kit.made("/permissions", grant).await;
    }
    let link = format!("/roles/{role}/access-policies/{policy}");
    let linked = send(&kit.s, "PUT", &link, Some(&kit.admin), Value::Null).await;
    assert_eq!(linked.status, 200, "{}", linked.body);
    role
}
