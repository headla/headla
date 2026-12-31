//! What only an administrator changes, as a person sees it who may change every setting and is no administrator (issue #1850). The closest
//! step is `people-fields` (`steps/users/field_rules_closed.rs`), whose person has a list of settings; this one holds the whole grant.
//!
//! On the settings page the boxes of the mail server are locked under one sentence that says why, and every other setting is open: a new
//! project name brings the save bar. The page of the sign-in providers says that it can only be read; it has no box to type in, no switch to
//! press and no Save button, and says nothing of the client secret but that one is saved. Pictures at 1440 and 390 px (light) go to
//! `shots/review-1850/`.

use crate::driver::Admin;
use crate::steps::auth::accounts::PASSWORD;
use crate::steps::items::form_rows::wraps;
use crate::steps::ui::faults::measured::{light_shots, light_shots_at};
use crate::steps::users::manager_kit::{self as kit, Made, Spec};
use crate::target::{Request, Target};
use serde_json::{json, Value};

crate::steps::auto_step!("settings-administrator-only", 382, |c, r| {
    let (began, made) = (std::time::Instant::now(), Made::default());
    let work = run(c.target, c.base, &made);
    kit::finish("settings-administrator-only", r, (c.target, &made, began), work).await;
});

/// The person who may change every setting.
const OFFICE: Spec = Spec {
    email: "settings-office@example.com",
    role: "Office 1850",
    grants: &[("headla:users", "select"), ("headla:settings", "select"), ("headla:settings", "update")],
};

/// What is wrong with the locked boxes of the mail server and the open ones of the other settings.
const SETTINGS: &str = r#"(() => {
  const out = [], names = s => [...document.querySelectorAll(s)].map(e => e.dataset.setting).join(' ');
  const closed = names('[data-setting][data-closed]');
  if (closed !== 'smtp_host smtp_port smtp_security smtp_username smtp_password mail_from') out.push(`the locked settings are ${closed}`);
  const boxes = [...document.querySelectorAll('[data-setting] :is(input, select, textarea, button)')];
  for (const b of boxes) if (b.matches(':disabled') !== !!b.closest('[data-closed]')) out.push(`${b.dataset.testid} is ${b.disabled ? 'locked' : 'open'}`);
  for (const b of boxes) if (b.closest('[data-closed]') && b.placeholder) out.push(`the locked box ${b.dataset.testid} shows the example ${b.placeholder}`);
  const notes = [...document.querySelectorAll('[data-testid=email-administrator-only]')], card = document.querySelector('[data-testid=email-card]');
  if (notes.length !== 1 || !card.contains(notes[0])) return [...out, `${notes.length} sentences say why the mail server is locked`];
  if (notes[0].innerText !== 'Only an administrator can change the mail server and the from address.') out.push(`the sentence is ${notes[0].innerText}`);
  const at = notes[0].getBoundingClientRect(), first = card.querySelector('[data-setting] .label').getBoundingClientRect();
  if (Math.abs(at.left - first.left) > 1 || at.bottom > first.top) out.push('the sentence does not stand above the first label, at its left edge');
  if (card.querySelector('[data-testid=smtp-password-toggle]')) out.push('the locked password has a button to show it');
  if (card.innerText.includes('Type here')) out.push('a locked box asks to type in it');
  if (document.querySelector('[data-testid=settings-fields-limited]')) out.push('the page says that the grant is limited');
  if (!document.querySelector('[data-testid=providers-card]')) out.push('the sign-in providers cannot be opened');
  return out;
})()"#;

/// What is wrong with the page of the sign-in providers, whose Google has a client id, a secret and a role of new accounts.
const PROVIDERS: &str = r#"(() => {
  const out = [], q = s => [...document.querySelectorAll(s)], page = document.querySelector('[data-testid=providers-page]');
  const said = q('[data-testid=page-read-only]').map(e => e.innerText).join('|');
  if (!said.includes('You can only read the sign-in providers') || !said.includes('Only an administrator can change them.')) out.push(`the notice says ${said}`);
  const open = [...page.querySelectorAll('input, select, textarea, button')].filter(e => !e.matches(':disabled') && !e.dataset.testid.startsWith('provider-redirect-copy-'));
  if (open.length) out.push(`these can be used: ${open.map(e => e.dataset.testid)}`);
  if (page.querySelector('[data-testid^=provider-save-], input')) out.push('there is a Save button or a box to type in');
  const words = [...page.querySelectorAll('[data-testid=provider-settings-google] .provider-words')].map(e => e.innerText).join('|');
  if (words !== "office-client|A secret is saved.|https://accounts.google.com|A role you can't see|Any domain") out.push(`the card of Google says ${words}`);
  for (const e of page.querySelectorAll('.provider-words')) if (e.scrollWidth > e.clientWidth + 1) out.push(`${e.innerText} is cut off`);
  return out;
})()"#;

/// Save what the card of Google shows, or take it away again, as the administrator.
async fn google(t: &Target, body: Value) -> Result<(), String> {
    let r = t.call(Request::new("PUT", "/auth/providers/google").token(Some(&kit::admin(t).await?)).body(body)).await;
    if r.status == 200 { Ok(()) } else { Err(format!("the provider: {} {}", r.status, r.text)) }
}

/// axe-core finds nothing on the page `name`.
async fn accessible(a: &Admin, name: &str) -> Result<(), String> {
    let found: Vec<String> = a.axe().await?.iter().map(|v| v.describe()).collect();
    if found.is_empty() { Ok(()) } else { Err(format!("axe-core on {name}: {}", found.join(" | "))) }
}

/// The two pages as the person sees them.
async fn look(a: &Admin) -> Result<(), String> {
    let dir = crate::shots::review_dir(1850).await?;
    a.goto("/admin/settings").await?;
    a.wait("[data-testid=email-card]").await?;
    for (w, h) in [(1440, 900), (390, 844)] {
        // Scrolled at the width of the picture, or the section is somewhere else in it.
        kit::sized(a, w, h).await?;
        a.eval::<bool>("(document.querySelector('#settings-email').scrollIntoView(), true)").await?;
        light_shots_at(a, &dir, "settings-email", SETTINGS, &[(w, h)]).await?;
    }
    accessible(a, "the settings").await?;
    // Issue #2001: a locked setting keeps the rows of its grid, so a label that wraps leaves its box beside the other one.
    kit::sized(a, 1440, 900).await?;
    wraps(a, "settings-locked", "[data-testid=email-card] .grid-2").await.map_err(|e| format!("the locked mail server: {e}"))?;
    // Another setting is open: a new name of the project brings the save bar, and Discard takes it away.
    a.set_value("[data-testid=project-input]", "Office").await?;
    a.wait("[data-testid=save-bar]").await?;
    a.click("[data-testid=settings-discard]").await?;
    a.wait_until("the save bar to go", "!document.querySelector('[data-testid=save-bar]')").await?;
    a.goto("/admin/sign-in-providers").await?;
    a.wait("[data-testid=provider-settings-google]").await?;
    light_shots(a, &dir, "sign-in-providers", PROVIDERS).await?;
    accessible(a, "the sign-in providers").await
}

async fn run(t: &Target, base: &str, made: &Made) -> Result<String, String> {
    kit::seed(t, made, &OFFICE).await?;
    google(t, json!({"client_id": "office-client", "client_secret": "office-secret", "signup_enabled": true, "signup_role": "editor"})).await?;
    let looked = async {
        let a = kit::open_as(base, OFFICE.email, PASSWORD).await?;
        let looked = look(&a).await;
        a.close().await;
        looked
    }
    .await;
    let back = google(t, json!({"client_id": "", "client_secret": "", "signup_enabled": false, "signup_role": ""})).await;
    crate::clean::all(looked, [back])?;
    Ok("a person who may change every setting and is no administrator finds the mail server locked under one sentence that says why and every other setting open, and reads the sign-in providers without a box, a switch or a Save button to use; both fit 1440 and 390 px and axe-core finds nothing".into())
}
