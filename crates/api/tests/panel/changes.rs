//! A change that renews the caller's own browser session (a new password, new recovery codes) after the switch went off: the change is
//! saved, and the browser gets no new cookie.

use super::{common, rig, Rig, CLEARED, EDITOR};
use headla_testkit::{with_env, EDITOR_PW};
use serde_json::{json, Value};

const NEW_PW: &str = "a new password for the editor 1119";

/// The editor, whose password is `password`, turns two-factor sign-in on as an API client: the recovery codes and the renewed `session`.
async fn two_factor_on(rig: &Rig, password: &str) -> Value {
    let access = common::sign_in(&rig.app, EDITOR, password).await;
    let setup = common::send(&rig.app, "POST", "/auth/2fa/setup", Some(&access), "").await;
    let secret = setup.1["data"]["secret"].as_str().unwrap_or_default();
    let code = headla_services::auth::twofactor::current_code(secret).await;
    let body = json!({ "code": code.unwrap_or_default() }).to_string();
    let enable = "/auth/2fa/enable";
    let (st, on) = common::send(&rig.app, "POST", enable, Some(&access), &body).await;
    assert_eq!(st, 200, "{on}");
    on["data"].clone()
}

#[tokio::test]
async fn a_change_of_the_own_account_is_saved_and_gives_no_browser_session_without_panel_access() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let open = rig.editor_opens("/auth/login", &[]).await;
        let access = open.body["data"]["access_token"].as_str().expect("on");
        let cookie = open.cookie("headla_refresh").expect("a session");
        let setup = common::send(&rig.app, "POST", "/auth/2fa/setup", Some(access), "").await;
        assert_eq!(setup.0, 200, "{}", setup.1);
        rig.switch("editor", false).await;
        let change = json!({"current_password": EDITOR_PW, "new_password": NEW_PW});
        let path = ("POST", "/auth/password/change");
        let jar = [("headla_refresh", cookie.as_str())];
        let done = rig.browser(path, Some(access), change, &jar).await;
        assert_eq!(done.status, 200, "{}", done.body);
        assert_eq!(done.body["data"], json!({"session": "ended"}));
        assert_eq!(done.all("set-cookie"), [CLEARED]);
        assert_eq!(done.all("cache-control"), ["no-store"]);
        assert_eq!(rig.sessions(EDITOR).await, 0);
        // The new password is saved, and an API client changes it and stays signed in.
        let access = common::sign_in(&rig.app, EDITOR, NEW_PW).await;
        let back = json!({"current_password": NEW_PW, "new_password": EDITOR_PW}).to_string();
        let (st, v) = common::send(&rig.app, path.0, path.1, Some(&access), &back).await;
        assert_eq!(st, 200, "{v}");
        assert!(v["data"]["refresh_token"].is_string(), "{v}");
    })
    .await;
}

#[tokio::test]
async fn new_recovery_codes_are_shown_also_when_the_browser_session_ends() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let data = &two_factor_on(&rig, EDITOR_PW).await;
        let access = data["session"]["access_token"].as_str().expect("renewed");
        let refresh = data["session"]["refresh_token"].as_str().expect("renewed");
        rig.switch("editor", false).await;
        let proof = json!({"password": EDITOR_PW, "code": data["recovery_codes"][0]});
        let jar = [("headla_refresh", refresh)];
        let codes = ("POST", "/auth/2fa/codes");
        let done = rig.browser(codes, Some(access), proof, &jar).await;
        assert_eq!(done.status, 200, "{}", done.body);
        let shown = done.body["data"]["recovery_codes"].as_array();
        assert_eq!(shown.map(Vec::len), Some(10), "{}", done.body);
        assert!(done.body["data"].get("refresh_token").is_none());
        assert_eq!(done.all("set-cookie"), [CLEARED]);
        assert_eq!(done.all("cache-control"), ["no-store"]);
        assert_eq!(rig.sessions(EDITOR).await, 0);
    })
    .await;
}

/// Closest test: `turning_two_factor_off_ends_the_other_sessions_and_renews_this_one` in `crates/server/tests/two_factor_sessions.rs`, whose
/// crate the merge gate does not run for a change of this one.
#[tokio::test]
async fn turning_two_factor_sign_in_off_renews_an_api_session_without_panel_access() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        // Without a second factor a password needs 15 characters or more; the demo password is short.
        let access = common::sign_in(&rig.app, EDITOR, EDITOR_PW).await;
        let long = json!({"current_password": EDITOR_PW, "new_password": NEW_PW}).to_string();
        let change = "/auth/password/change";
        let (st, v) = common::send(&rig.app, "POST", change, Some(&access), &long).await;
        assert_eq!(st, 200, "{v}");
        let on = two_factor_on(&rig, NEW_PW).await;
        let access = on["session"]["access_token"].as_str().expect("renewed");
        rig.switch("editor", false).await;
        let proof = json!({"password": NEW_PW, "code": on["recovery_codes"][0]}).to_string();
        let off = "/auth/2fa/disable";
        let (st, v) = common::send(&rig.app, "POST", off, Some(access), &proof).await;
        assert_eq!(st, 200, "{v}");
        let next = v["data"]["access_token"].as_str().expect("a new token");
        let (st, me) = common::send(&rig.app, "GET", "/users/me", Some(next), "").await;
        assert_eq!(st, 200, "{me}");
        // The password alone is enough again.
        common::sign_in(&rig.app, EDITOR, NEW_PW).await;
    })
    .await;
}

/// Closest test: `turning_it_off_on_an_administrator_role_is_refused` in `panel.rs`, which makes roles and refuses a change; the file
/// is near the 300-line limit.
#[tokio::test]
async fn a_deleted_role_without_panel_access_is_gone() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let shoppers = json!({"name": "Shoppers", "admin_access": false});
        let made = rig.admin("POST", "/roles", shoppers).await;
        let path = format!("/roles/{}", made["id"].as_str().expect("an id"));
        for (method, want) in [("GET", 200), ("DELETE", 204), ("GET", 404)] {
            let (st, v) = common::send(&rig.app, method, &path, Some(&rig.admin), "").await;
            assert_eq!(st, want, "{method}: {v}");
        }
    })
    .await;
}
