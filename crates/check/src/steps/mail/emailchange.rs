//! Issue #68: changing the email address through the account page, with the log mail transport
//! (no mail server). The password is asked for, the change stays pending, the new address gets a
//! link and the old one a notice, the address changes only when the link is used (by a click on
//! its page) and the old address is told. A wrong password, a used link and the rest of the cases
//! are in the integration tests (they are quick there; a browser step is not).

use super::links::{link_in, loaded_again, open};
use super::mailflows::{mail_to, remove, signed_out, then_admin_again};
use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use headla::Started;
use serde_json::json;
use std::path::PathBuf;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::local("email", 430)];

const OLD: &str = "mover@example.com";
const NEW: &str = "mover.new@example.com";
const PASSWORD: &str = "a long mover passphrase";

/// Type the new address and a password on the account page and send the request.
async fn request(a: &Admin, password: &str) -> Result<(), String> {
    a.set_value("[data-testid=new-email]", NEW).await?;
    a.set_value("[data-testid=email-password]", password)
        .await?;
    a.click("[data-testid=change-email]").await
}

async fn flow(a: &Admin, t: &Target, dir: &PathBuf, admin: &str) -> Result<String, String> {
    let made = json!({"email": OLD, "password": PASSWORD, "roles": ["editor"]});
    t.call(Request::new("POST", "/users").token(Some(admin)).body(made))
        .await;
    signed_out(a).await?;
    a.sign_in(OLD, PASSWORD).await?;
    a.goto("/admin/account").await?;
    a.wait("[data-testid=email-card]").await?;
    request(a, PASSWORD).await?;
    a.wait("[data-testid=email-pending]").await?;
    // The link goes to the new address and a notice to the old one; nothing has changed yet.
    let confirm = mail_to(dir, NEW, "Confirm your new").await?;
    let notice = mail_to(dir, OLD, "change of your").await?;
    if !notice.contains(NEW) || notice.contains("token=") {
        return Err(format!("the notice to the old address is wrong: {notice}"));
    }
    if t.login(OLD, PASSWORD).await.is_none() || t.login(NEW, PASSWORD).await.is_some() {
        return Err("the address changed before the link was used".into());
    }
    // Opening the page does nothing (it is public: signed in or not); the button applies the change.
    let link = link_in(&confirm, "confirm-email")?;
    open(a, &link, "confirm-email").await?;
    // A page that was loaded again has no secret; the link still works, opened in the same tab.
    loaded_again(a, "confirm-email").await?;
    open(a, &link, "confirm-email").await?;
    if t.login(NEW, PASSWORD).await.is_some() {
        return Err("opening the link page applied the change".into());
    }
    a.click("[data-testid=confirm-email-submit]").await?;
    a.wait("[data-testid=email-confirmed]").await?;
    if t.login(NEW, PASSWORD).await.is_none() || t.login(OLD, PASSWORD).await.is_some() {
        return Err("the new address does not sign in, or the old one still does".into());
    }
    mail_to(dir, OLD, "was changed").await?;
    remove(t, admin, NEW).await;
    Ok("the account page asked for the password; the new address got a confirmation link and the old one a notice while the address stayed; the secret left the address bar, and a page loaded again asked for the link again; opening the link page changed nothing and its button applied the change once; the old address was told".into())
}

pub(crate) async fn email_change(a: &Admin, t: &Target, local: &Started, r: &mut Report) {
    let checked = then_admin_again(a, t, local, async |dir, admin| flow(a, t, dir, admin).await).await;
    match checked {
        Ok(d) => r.record("email", true, d),
        Err(e) => r.record("email", false, format!("{e} (at {})", a.path().await)),
    }
}
