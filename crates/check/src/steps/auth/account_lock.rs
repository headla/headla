//! The account lock (issue #283), through the API of a running server: three wrong passwords lock a new account (the limit
//! is set to 3 and then put back), the right password is then refused with the answer of a wrong one, the lock is in the
//! account and in the activity list, an administrator lifts it, and the person signs in again. The lock settings the step
//! found are read first and put back, and the account is removed, however the step ends (review of issue #412: it used
//! to write the defaults back over a project's own settings).

use crate::target::{Request, Response, Target};
use serde_json::json;
use std::time::Instant;

// The step of this file: it calls the API only, so it runs after the browser has closed (issue #295).
crate::steps::auto_step!("account-lock", 563, |c, r| {
    let began = Instant::now();
    let outcome = match c.target.login("admin@example.com", crate::password::demo()).await {
        Some(admin) => checked(c.target, &admin).await,
        None => Err("could not sign in as the administrator through the API".to_string()),
    };
    match outcome {
        Ok(d) => r.record_timed("account-lock", true, d, began.elapsed()),
        Err(e) => r.record_timed("account-lock", false, e, began.elapsed()),
    }
});

const EMAIL: &str = "lock-check@example.com";
/// At least as long as the longest password rule a step sets (issue #446: 17 characters were refused under a rule of 20; the
/// test `every_password_a_step_gives_an_account_meets_the_longest_rule_a_step_sets` holds it).
const PASSWORD: &str = "lock-check-pass-word-1";
const WRONG: &str = "not the password";
/// The address the lock step's sign-ins come from: failed sign-ins count per address, and this keeps them off the
/// budget of the other steps (issue #283).
const PEER: &str = "10.77.0.1:40000";

/// A sign-in with `password`, through the API.
async fn sign_in(t: &Target, password: &str) -> Response {
    let body = json!({"email": EMAIL, "password": password});
    t.call(Request::new("POST", "/auth/login").body(body).sent_from(PEER))
        .await
}

/// Lock the account `id` of `email`: three wrong passwords while the limit is three; the settings found are put back before this returns.
pub(crate) async fn lock_account(t: &Target, admin: &str, (email, id): (&str, &str)) -> Result<(), String> {
    let read = t.call(Request::new("GET", "/settings").token(Some(admin))).await;
    let found = lock_of(read.data()).ok_or_else(|| format!("could not read the lock settings: {} {}", read.status, read.text))?;
    let tried = async {
        set_lock(t, admin, json!({"account_lock_failures": 3, "account_lock_minutes": 30})).await?;
        for _ in 0..3 {
            let body = json!({"email": email, "password": WRONG});
            t.call(Request::new("POST", "/auth/login").body(body).sent_from(PEER)).await;
        }
        let person = t.call(Request::new("GET", &format!("/users/{id}")).token(Some(admin))).await;
        let locked = person.data()["locked_until"].is_string();
        locked.then_some(()).ok_or_else(|| format!("three wrong passwords did not lock {email}: {}", person.text))
    }
    .await;
    tried.and(set_lock(t, admin, found).await)
}

/// Set the account lock: `body` holds the failures that lock an account and the minutes it stays locked.
async fn set_lock(t: &Target, admin: &str, body: serde_json::Value) -> Result<(), String> {
    crate::steps::settings::kept::save(t, admin, body)
        .await
        .map_err(|e| format!("could not set the lock: {e}"))
}

/// The two lock settings of a reading of `GET /settings`, as the body that puts them back; None when either is missing.
fn lock_of(settings: &serde_json::Value) -> Option<serde_json::Value> {
    let failures = settings.get("account_lock_failures")?.as_u64()?;
    let minutes = settings.get("account_lock_minutes")?.as_u64()?;
    Some(json!({"account_lock_failures": failures, "account_lock_minutes": minutes}))
}

/// Read the lock settings, make the account, run the lock, and then remove the account and put the settings back.
async fn checked(t: &Target, admin: &str) -> Result<String, String> {
    let read = t
        .call(Request::new("GET", "/settings").token(Some(admin)))
        .await;
    let Some(found) = lock_of(read.data()) else {
        return Err(format!("could not read the lock settings: {} {}", read.status, read.text));
    };
    let made = t
        .call(
            Request::new("POST", "/users")
                .token(Some(admin))
                .body(json!({"email": EMAIL, "password": PASSWORD})),
        )
        .await;
    let id = made.data()["id"].as_str().unwrap_or("").to_string();
    if id.is_empty() {
        return Err(format!("could not make the account: {}", made.text));
    }
    let result = lock_and_lift(t, admin, &id).await;
    let restored = set_lock(t, admin, found).await;
    let _ = t
        .call(Request::new("DELETE", &format!("/users/{id}")).token(Some(admin)))
        .await;
    result.and_then(|done| restored.map(|()| done))
}

async fn lock_and_lift(t: &Target, admin: &str, id: &str) -> Result<String, String> {
    set_lock(t, admin, json!({"account_lock_failures": 3, "account_lock_minutes": 1})).await?;
    // The answer of the last wrong password is the one the right password must match: one sign-in fewer, so the email's
    // own limit (five tries, issue #749) still lets the sign-in after the lift through.
    let mut wrong = None;
    for _ in 0..3 {
        let r = sign_in(t, WRONG).await;
        if r.status != 401 {
            return Err(format!("a wrong password answered {} {}", r.status, r.text));
        }
        wrong = Some(r);
    }
    let wrong = wrong.ok_or("no wrong password was sent")?;
    let refused = sign_in(t, PASSWORD).await;
    if refused.status != 401 || refused.text != wrong.text {
        return Err(format!(
            "the right password, while locked, answered {} {}; a wrong one {} {}",
            refused.status, refused.text, wrong.status, wrong.text
        ));
    }
    let locked = t
        .call(Request::new("GET", &format!("/users/{id}")).token(Some(admin)))
        .await;
    let until = locked.data()["locked_until"].as_str().unwrap_or("").to_string();
    if until.is_empty() {
        return Err("the account does not show its lock".into());
    }
    let lifted = t
        .call(Request::new("POST", &format!("/users/{id}/unlock")).token(Some(admin)))
        .await;
    if lifted.status != 204 {
        return Err(format!("the lock was not lifted: {} {}", lifted.status, lifted.text));
    }
    let back = sign_in(t, PASSWORD).await;
    if back.status != 200 {
        return Err(format!("after the lift the right password answered {} {}", back.status, back.text));
    }
    let log = t
        .call(Request::new("GET", "/activity?action=account_locked&limit=50").token(Some(admin)))
        .await;
    let logged = log.text.contains("account_locked") && log.text.contains(id);
    if !logged {
        return Err("the lock is not in the activity list".into());
    }
    Ok(format!(
        "three wrong passwords lock the account until {until}; the right one is refused like a wrong one; the administrator lifts the lock and the person signs in again"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_settings_found_are_the_ones_put_back() {
        let found = json!({"project_name": "Shop", "account_lock_failures": 7, "account_lock_minutes": 30});
        assert_eq!(
            lock_of(&found),
            Some(json!({"account_lock_failures": 7, "account_lock_minutes": 30}))
        );
        assert_eq!(lock_of(&json!({"account_lock_failures": 7})), None, "both or nothing");
    }
}
