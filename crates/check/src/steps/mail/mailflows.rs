//! Issue #28: the two email flows through the real pages, with the log transport
//! (no mail server): an administrator invites someone, who chooses their own password
//! from the emailed link; and a person who forgot their password gets a link, which
//! works once. The messages are jobs of the queue, sent by the self-test's workers.

use super::links::{link_in, loaded_again, open};
use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use headla::libs::mail::Mode;
use headla::Started;
use serde_json::json;
use std::path::PathBuf;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[
    crate::steps::StepInfo::local("invite", 410),
    crate::steps::StepInfo::local("reset", 420),
];

const ANSWER: &str = "If an account exists for that email, we've sent a reset link.";

/// The folder the log transport writes to.
pub(crate) fn outbox(local: &Started) -> Result<PathBuf, String> {
    match local.mailer.mode() {
        Mode::Log(dir) => Ok(dir.clone()),
        Mode::Smtp => Err("the self-test server must use the log mail transport".into()),
    }
}

/// The text of the message to `to` whose subject has `subject`, once the worker has written it
/// (waits for the file, at most `wait::WORKER`). A file is read whole: the log transport writes it
/// under another name first and renames it, so half a message is never seen.
pub(crate) async fn mail_to(dir: &PathBuf, to: &str, subject: &str) -> Result<String, String> {
    let what = format!("an email to {to} with \"{subject}\" in the outbox");
    crate::wait::until(&what, crate::wait::WORKER, || async {
        let files = std::fs::read_dir(dir).ok()?;
        files
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .find(|t| t.contains(&format!("To: {to}")) && t.contains(subject))
    })
    .await
}

/// Where the messages are, for a step that failed: rows still in the outbox, the mail jobs by state
/// and the errors of the failed ones. A flaky step then says what happened instead of "no email".
async fn mail_state(local: &Started) -> String {
    let queue = headla::jobs::queue(local);
    let pool = &local.db.pool;
    let waiting: i64 = sqlx::query_scalar("SELECT count(*) FROM headla_outbox")
        .fetch_one(pool)
        .await
        .unwrap_or(-1);
    let by_state: Vec<(String, i64)> = sqlx::query_as(MAIL_JOBS)
        .bind(queue.name())
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    format!("outbox rows {waiting}; mail jobs by state {by_state:?}")
}

/// The state of every `mail.send` job of this project's queue, counted.
const MAIL_JOBS: &str =
    "SELECT status || ' ' || coalesce(last_result ->> 'Err', ''), count(*) FROM apalis.jobs \
    WHERE job_type = $1 AND convert_from(job, 'UTF8')::jsonb ->> 'name' = 'mail.send' GROUP BY 1";

/// How many messages to `to` were written.
fn mails_to(dir: &PathBuf, to: &str) -> usize {
    std::fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
                .filter(|e| {
                    std::fs::read_to_string(e.path())
                        .is_ok_and(|t| t.contains(&format!("To: {to}")))
                })
                .count()
        })
        .unwrap_or(0)
}

/// Sign out the browser's session the way a person does: the Sign out button when the admin is
/// open (the server ends the session and removes the refresh cookie), else the same request from
/// the page and a reload. Nothing is cleared by hand: the admin keeps no session in the page's
/// storage, and the cookie is `HttpOnly`. Then the sign-in page shows.
pub(crate) async fn signed_out(a: &Admin) -> Result<(), String> {
    if a.count("[data-testid=sign-out]").await > 0 {
        a.click("[data-testid=sign-out]").await?;
        return a.wait("[data-testid=login-card]").await;
    }
    let out = "fetch('/auth/logout', {method: 'POST', headers: {'X-Headla-Csrf': '1', \
        'Content-Type': 'application/json'}, body: '{}'}).then(r => r.status)";
    let status: u16 = a.eval(out).await?;
    if status != 204 {
        return Err(format!("signing out answered {status}, not 204"));
    }
    a.goto("/admin/").await?;
    a.wait("[data-testid=login-card]").await
}

/// Run a mail flow with the server's outbox and the administrator's token, then sign the browser back in as the administrator
/// for the steps that follow, whatever the flow said.
pub(crate) async fn then_admin_again(
    a: &Admin,
    t: &Target,
    local: &Started,
    flow: impl AsyncFnOnce(&PathBuf, &str) -> Result<String, String>,
) -> Result<String, String> {
    let dir = outbox(local)?;
    let admin = t.admin_token().await?;
    let said = flow(&dir, &admin).await;
    signed_out(a).await?;
    a.sign_in("admin@example.com", crate::password::demo())
        .await?;
    said
}

/// Use the link of `mail` on the set-password page and choose `password`.
async fn choose(a: &Admin, mail: &str, password: &str) -> Result<String, String> {
    let link = link_in(mail, "set-password")?;
    open(a, &link, "set-password").await?;
    a.type_into("[data-testid=new-password]", password).await?;
    a.type_into("[data-testid=repeat-password]", password)
        .await?;
    a.click("[data-testid=set-password-submit]").await?;
    a.wait("[data-testid=password-set]").await?;
    Ok(link)
}

/// A link that was used says so when tried again.
async fn dead_link(a: &Admin, path: &str) -> Result<(), String> {
    open(a, path, "set-password").await?;
    a.type_into("[data-testid=new-password]", "another chosen pass 99")
        .await?;
    a.type_into("[data-testid=repeat-password]", "another chosen pass 99")
        .await?;
    a.click("[data-testid=set-password-submit]").await?;
    a.wait("[data-testid=set-password-error]").await?;
    let said = a.text("[data-testid=set-password-error]").await?;
    if said.contains("no longer works") {
        Ok(())
    } else {
        Err(format!("a used link answered \"{said}\""))
    }
}

/// Remove a user made for the check (the other steps count the demo users).
pub(crate) async fn remove(t: &Target, admin: &str, email: &str) {
    let list = t
        .call(Request::new("GET", "/users").token(Some(admin)))
        .await;
    let id = list
        .data()
        .as_array()
        .and_then(|l| l.iter().find(|u| u["email"] == email))
        .and_then(|u| u["id"].as_str())
        .map(String::from);
    if let Some(id) = id {
        t.call(Request::new("DELETE", &format!("/users/{id}")).token(Some(admin)))
            .await;
    }
}

/// An administrator invites someone on the new-user page; they choose a password.
async fn invite_flow(a: &Admin, t: &Target, dir: &PathBuf, admin: &str) -> Result<String, String> {
    let email = "invitee@example.com";
    a.goto("/admin/users/new").await?;
    a.wait("[data-testid=user-invite]").await?;
    if a.count("[data-testid=user-password]").await != 0 {
        return Err("the new-user form asks for a password although it invites by email".into());
    }
    a.type_into("[data-testid=user-email]", email).await?;
    a.type_into("[data-testid=user-first-name]", "Ina").await?;
    let roles = super::invite_roles::chosen_roles(a).await?;
    a.click("[data-testid=user-save]").await?;
    a.wait_toast("Invite sent").await?;
    let held = super::invite_roles::roles_of(t, admin, email).await;
    if held != ["018f0000-0000-7000-8000-00000000000b"] {
        return Err(format!("the invite was for the role Author only, and the person holds {held:?}"));
    }
    a.wait("[data-testid=invited-note]").await?;
    let early = t.login(email, "anything at all 1").await;
    let mail = mail_to(dir, email, "You are invited to").await?;
    if early.is_some() || !mail.contains("Hello Ina") {
        return Err(format!(
            "signed in before the link, or the message is wrong: {mail}"
        ));
    }
    signed_out(a).await?;
    let link = choose(a, &mail, "ina picks this one 77").await?;
    a.click("[data-testid=go-to-sign-in]").await?;
    a.wait("[data-testid=login-card]").await?;
    a.sign_in(email, "ina picks this one 77").await?;
    dead_link(a, &link).await?;
    remove(t, admin, email).await;
    Ok(format!("an administrator invited a person on the new-user page (no password asked); {roles}; the email, a queued job, had a one-time link; the person chose their own password and signed in; the used link answered \"no longer works\""))
}

pub(crate) async fn invite(a: &Admin, t: &Target, local: &Started, r: &mut Report) {
    let checked = then_admin_again(a, t, local, async |dir, admin| invite_flow(a, t, dir, admin).await).await;
    match checked {
        Ok(d) => r.record("invite", true, d),
        Err(e) => {
            let page: String = a.text("body").await.unwrap_or_else(|e| format!("(could not be read: {e})")).chars().take(200).collect();
            let mail = mail_state(local).await;
            let at = a.path().await;
            r.record(
                "invite",
                false,
                format!("{e} (at {at}; {mail}; the page says: {page})"),
            )
        }
    }
}

/// Ask for a link on the forgot page; the page's answer.
async fn ask(a: &Admin, email: &str) -> Result<String, String> {
    signed_out(a).await?;
    a.click("[data-testid=forgot-link]").await?;
    a.wait("[data-testid=forgot-page]").await?;
    a.type_into("[data-testid=forgot-email]", email).await?;
    a.click("[data-testid=forgot-submit]").await?;
    a.wait("[data-testid=forgot-answer]").await?;
    a.text("[data-testid=forgot-answer]").await
}

async fn reset_flow(a: &Admin, t: &Target, dir: &PathBuf, admin: &str) -> Result<String, String> {
    let email = "forgetful@example.com";
    let made = json!({"email": email, "password": "the old password 1234", "roles": ["editor"]});
    t.call(Request::new("POST", "/users").token(Some(admin)).body(made))
        .await;
    let (known, unknown) = (
        ask(a, email).await?,
        ask(a, "nobody-here@example.com").await?,
    );
    if known != unknown || !known.contains(ANSWER) {
        return Err(format!("the page answered \"{known}\" and \"{unknown}\""));
    }
    let mail = mail_to(dir, email, "Reset your").await?;
    if mails_to(dir, "nobody-here@example.com") != 0 {
        return Err("a message was written for an address with no account".into());
    }
    // A page that was loaded again has no secret; the link still works, opened in the same tab.
    open(a, &link_in(&mail, "set-password")?, "set-password").await?;
    loaded_again(a, "set-password").await?;
    let link = choose(a, &mail, "a brand new pass of 55").await?;
    let old = t.login(email, "the old password 1234").await;
    let new = t.login(email, "a brand new pass of 55").await;
    if old.is_some() || new.is_none() {
        return Err(format!(
            "old password works: {}, new one works: {}",
            old.is_some(),
            new.is_some()
        ));
    }
    dead_link(a, &link).await?;
    mail_to(dir, email, "password was changed").await?;
    remove(t, admin, email).await;
    Ok("the forgot page gave the same answer for a known and an unknown address and only the known one got an email; its one-time link, whose secret left the address bar, asked to be opened again after a reload, set a new password (the old one stopped), worked once, and the person was told the password changed".into())
}

pub(crate) async fn reset(a: &Admin, t: &Target, local: &Started, r: &mut Report) {
    let checked = then_admin_again(a, t, local, async |dir, admin| reset_flow(a, t, dir, admin).await).await;
    match checked {
        Ok(d) => r.record("reset", true, d),
        Err(e) => {
            let (mail, at) = (mail_state(local).await, a.path().await);
            r.record("reset", false, format!("{e} (at {at}; {mail})"))
        }
    }
}
