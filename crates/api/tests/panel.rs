//! "May use the admin" (issue #1119) through the API router of this crate: a person whose roles have the switch off gets no browser
//! session by any sign-in, loses the one they have when it is renewed, and uses the API with their grants as before.
//!
//! The closest tests are in `crates/server/tests/cookie_session.rs`, which sign in to the admin through the whole app. They cannot be
//! extended: the merge gate's mutation run (#521) runs only the tests of the crate it changes, so the handlers of `headla-api` need a
//! test in `headla-api` that reaches them.

#[path = "panel/changes.rs"]
mod changes;
mod common;
#[path = "panel/faults.rs"]
mod faults;
#[path = "panel/methods.rs"]
mod methods;

use axum::http::HeaderValue;
use common::Answer;
use headla_testkit::http::request;
use headla_testkit::{with_env, Env, ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};

const EDITOR: &str = "editor@example.com";
const REFUSED: &str = "This account may not use the admin.";
/// What removes the refresh cookie of a project served over plain HTTP.
const CLEARED: &str = "headla_refresh=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0";
const AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:125.0) Gecko/20100101 Firefox/125.0";

/// The API and the administrator's access token.
struct Rig {
    app: axum::Router,
    admin: String,
}

/// What a browser reads from an answer.
impl Answer {
    /// The value the answer sets the cookie `name` to; none when it sets none or removes it.
    fn cookie(&self, name: &str) -> Option<String> {
        let set = self.all("set-cookie");
        let given = set.iter().find_map(|c| c.strip_prefix(&format!("{name}=")));
        let value = given?.split(';').next()?;
        (!value.is_empty()).then(|| value.to_string())
    }

    /// The 403 of a person who may not use the admin, with no cookie and no token.
    fn assert_refused(&self) {
        assert_eq!(self.status, 403, "{}", self.body);
        let said = (&self.body["code"], &self.body["detail"]);
        assert_eq!(said, (&json!("PERMISSION_DENIED"), &json!(REFUSED)));
        assert_eq!(self.cookie("headla_refresh"), None, "{:?}", self.headers);
        assert!(!self.body.to_string().contains("token"), "{}", self.body);
    }
}

async fn rig(env: &Env) -> Rig {
    let (app, admin) = common::as_admin(env).await;
    Rig { app, admin }
}

impl Rig {
    /// `method path` as the administrator; the `data` of the answer, which has to be a success.
    async fn admin(&self, method: &str, path: &str, body: Value) -> Value {
        let text = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        let (st, v) = common::send(&self.app, method, path, Some(&self.admin), &text).await;
        assert!(st < 300, "{method} {path}: {st} {v}");
        v["data"].clone()
    }

    /// Turn "May use the admin" of `role` on or off.
    async fn switch(&self, role: &str, on: bool) {
        let body = json!({ "admin_access": on });
        let saved = self.admin("PATCH", &format!("/roles/{role}"), body).await;
        assert_eq!(saved["admin_access"], on, "{saved}");
    }

    /// A request of the admin in a browser that has the `cookies` (name, value), as the person of `token` when there is one.
    async fn browser(
        &self,
        (method, path): (&str, &str),
        token: Option<&str>,
        body: Value,
        cookies: &[(&str, &str)],
    ) -> Answer {
        let text = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        let mut req = request(method, path, token, &text);
        let headers = req.headers_mut();
        headers.insert("x-headla-csrf", HeaderValue::from_static("1"));
        headers.insert("user-agent", HeaderValue::from_static(AGENT));
        if !cookies.is_empty() {
            let jar: Vec<String> = cookies.iter().map(|(n, v)| format!("{n}={v}")).collect();
            let jar = HeaderValue::from_str(&jar.join("; ")).expect("a cookie header");
            headers.insert("cookie", jar);
        }
        common::exchange(&self.app, req).await
    }

    /// The editor signs in to the admin at `path`.
    async fn editor_opens(&self, path: &str, cookies: &[(&str, &str)]) -> Answer {
        let body = json!({"email": EDITOR, "password": EDITOR_PW, "session": "cookie"});
        self.browser(("POST", path), None, body, cookies).await
    }

    /// The browser that has the refresh cookie `token` renews its session.
    async fn renew(&self, token: &str) -> Answer {
        let jar = [("headla_refresh", token)];
        self.browser(("POST", "/auth/refresh"), None, json!({}), &jar)
            .await
    }

    /// How many sessions the person with this email has.
    async fn sessions(&self, email: &str) -> usize {
        let people = self.admin("GET", "/users", Value::Null).await;
        let list = people.as_array().cloned().unwrap_or_default();
        let person = list.iter().find(|p| p["email"] == email);
        let id = person.and_then(|p| p["id"].as_str()).expect("the person");
        let path = format!("/users/{id}/sessions");
        let sessions = self.admin("GET", &path, Value::Null).await;
        sessions.as_array().map(Vec::len).expect("a list")
    }
}

#[tokio::test]
async fn a_browser_sign_in_without_panel_access_is_403_and_leaves_no_session_and_no_cookie() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let open = rig.editor_opens("/auth/login", &[]).await;
        assert_eq!(open.status, 200, "on by default: {}", open.body);
        let had = open.cookie("headla_refresh").expect("a session");
        assert_eq!(rig.sessions(EDITOR).await, 1);
        rig.switch("editor", false).await;
        rig.editor_opens("/auth/login", &[]).await.assert_refused();
        assert_eq!(rig.sessions(EDITOR).await, 1, "only the one from before");
        // A refused sign-in ends nothing else: the session this browser had (here of the administrator) stays.
        let login =
            json!({"email": "admin@example.com", "password": ADMIN_PW, "session": "cookie"});
        let jar = [("headla_refresh", had.as_str())];
        let other = rig
            .browser(("POST", "/auth/login"), None, login, &jar)
            .await;
        let other = other.cookie("headla_refresh").expect("the administrator");
        assert_eq!(
            rig.sessions(EDITOR).await,
            0,
            "a sign-in that works ends it"
        );
        let jar = [("headla_refresh", other.as_str())];
        rig.editor_opens("/auth/login", &jar).await.assert_refused();
        assert_eq!(rig.renew(&other).await.status, 200);
        // On again, the same person gets in.
        rig.switch("editor", true).await;
        assert_eq!(rig.editor_opens("/auth/login", &[]).await.status, 200);
    })
    .await;
}

#[tokio::test]
async fn the_same_person_signs_in_with_tokens_in_the_answer_and_reads_data() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let before = common::sign_in(&rig.app, EDITOR, EDITOR_PW).await;
        let abilities = "/users/me/abilities";
        let (_, may) = common::send(&rig.app, "GET", abilities, Some(&before), "").await;
        rig.switch("editor", false).await;
        let login = json!({"email": EDITOR, "password": EDITOR_PW}).to_string();
        let (st, v) = common::send(&rig.app, "POST", "/auth/login", None, &login).await;
        assert_eq!(st, 200, "{v}");
        let text = |k: &str| v["data"][k].as_str().unwrap_or_default().to_string();
        let (access, refresh) = (text("access_token"), text("refresh_token"));
        let read = common::send(&rig.app, "GET", "/items/articles", Some(&access), "").await;
        assert_eq!(read.0, 200, "{}", read.1);
        let (_, still) = common::send(&rig.app, "GET", abilities, Some(&access), "").await;
        assert_eq!(still, may, "the grants are the same");
        let body = json!({ "refresh_token": refresh }).to_string();
        let (st, v) = common::send(&rig.app, "POST", "/auth/refresh", None, &body).await;
        assert_eq!(st, 200, "an API client renews: {v}");
        // The token of an API session is no way into the admin.
        let next = v["data"]["refresh_token"].as_str().unwrap_or_default();
        rig.renew(next).await.assert_refused();
    })
    .await;
}

#[tokio::test]
async fn a_browser_refresh_after_the_switch_went_off_is_403_and_the_session_ends() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let open = rig.editor_opens("/auth/login", &[]).await;
        let first = open.cookie("headla_refresh").expect("a session");
        let renewed = rig.renew(&first).await;
        assert_eq!(renewed.status, 200, "{}", renewed.body);
        let second = renewed.cookie("headla_refresh").expect("a new cookie");
        rig.switch("editor", false).await;
        let refused = rig.renew(&second).await;
        refused.assert_refused();
        assert_eq!(refused.all("set-cookie"), [CLEARED]);
        assert_eq!(rig.sessions(EDITOR).await, 0);
        assert_eq!(rig.renew(&second).await.status, 401, "the session is gone");
        // A browser that raced its own renewal gets no access token either, and its session ends.
        rig.switch("editor", true).await;
        let open = rig.editor_opens("/auth/login", &[]).await;
        let first = open.cookie("headla_refresh").expect("a session");
        assert_eq!(rig.renew(&first).await.status, 200);
        rig.switch("editor", false).await;
        let raced = rig.renew(&first).await;
        raced.assert_refused();
        assert_eq!(rig.sessions(EDITOR).await, 0);
        // The role is also limited to some networks (issue #1173), and this browser is in none of them: that refusal comes first and
        // keeps the session, the cookie and the token (issue #1251).
        rig.switch("editor", true).await;
        let open = rig.editor_opens("/auth/login", &[]).await;
        let kept = open.cookie("headla_refresh").expect("a session");
        rig.switch("editor", false).await;
        env.limit_role("editor", "203.0.113.0/24").await.unwrap();
        let outside = rig.renew(&kept).await;
        assert_eq!(outside.status, 403, "{}", outside.body);
        let why = "Your role can't be used from this address.";
        assert_eq!(outside.body["detail"], why);
        assert!(outside.all("set-cookie").is_empty(), "the cookie stays");
        assert_eq!(rig.sessions(EDITOR).await, 1, "so does the session");
        let open = json!({"ip_allow": [], "admin_access": true});
        rig.admin("PATCH", "/roles/editor", open).await;
        assert_eq!(rig.renew(&kept).await.status, 200, "and the token");
    })
    .await;
}

#[tokio::test]
async fn turning_it_off_on_an_administrator_role_is_refused() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let path = "/roles/administrator";
        let off = json!({"admin_access": false}).to_string();
        let (st, v) = common::send(&rig.app, "PATCH", path, Some(&rig.admin), &off).await;
        assert_eq!(
            (st, &v["errors"][0]["field"]),
            (400, &json!("admin_access")),
            "{v}"
        );
        let role = rig.admin("GET", path, Value::Null).await;
        assert_eq!(role["admin_access"], true);
        // A new role has the switch on, unless it is made with it off; a change that does not name it leaves it.
        for (body, on) in [
            (json!({"name": "Staff"}), true),
            (json!({"name": "Shoppers", "admin_access": false}), false),
        ] {
            let made = rig.admin("POST", "/roles", body).await;
            assert_eq!(made["admin_access"], on, "{made}");
            let path = format!("/roles/{}", made["id"].as_str().unwrap_or_default());
            let named = rig.admin("PATCH", &path, json!({"description": "x"})).await;
            assert_eq!(named["admin_access"], on, "{named}");
        }
    })
    .await;
}

#[tokio::test]
async fn users_me_shows_the_flag() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let editor = common::sign_in(&rig.app, EDITOR, EDITOR_PW).await;
        for on in [true, false] {
            rig.switch("editor", on).await;
            for (token, want) in [(&editor, on), (&rig.admin, true)] {
                let (st, me) = common::send(&rig.app, "GET", "/users/me", Some(token), "").await;
                assert_eq!(
                    (st, &me["data"]["admin_access"]),
                    (200, &json!(want)),
                    "{me}"
                );
            }
        }
    })
    .await;
}
