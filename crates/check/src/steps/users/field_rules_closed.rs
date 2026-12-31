//! What a person who holds a grant limited to some fields finds closed (issue #1249): the page of a person and the project settings. A helper
//! of `people-fields` (`field_rules.rs`), whose file would pass 300 lines with it; the step opens no page of its own.
//!
//! The grant of the person changes the first and the last name, the password and the status of people, and every setting but the default language. The
//! form of a person has the address and the roles locked with one note on each tab, and its Sessions tab, which lists a device, no button to sign a device out
//! or to reset the two-factor sign-in; the settings page locks the default language with one note, beside the mail server. Pictures go to `shots/review-1249/`.

use super::manager_kit as kit;
use crate::driver::Admin;
use serde::Deserialize;

/// What the open page of a person shows: which boxes are locked, the note, and what looks wrong.
const FORM: &str = r#"(() => {
  const q = s => document.querySelector(s), off = e => !!e && (e.matches(':disabled') || e.getAttribute('aria-disabled') === 'true');
  const box = s => q(s)?.getBoundingClientRect().height ?? 0, note = q('[data-testid=user-fields-limited]');
  const heights = ['user-email', 'user-first-name', 'user-last-name'].map(t => Math.round(box(`[data-testid=${t}]`)));
  return { off: Object.fromEntries(['user-email', 'user-first-name', 'user-last-name', 'user-status', 'user-password'].map(t => [t, q(`[data-testid=${t}]`) ? off(q(`[data-testid=${t}]`)) : null])),
    notes: document.querySelectorAll('[data-testid=user-fields-limited]').length, said: note ? note.innerText : '',
    cut: note ? note.scrollWidth > note.clientWidth + 1 : false, even: new Set(heights).size === 1 && heights[0] > 0 }; })()"#;

#[derive(Deserialize)]
struct Form {
    off: std::collections::BTreeMap<String, Option<bool>>,
    notes: usize,
    said: String,
    cut: bool,
    even: bool,
}

/// Whether every box of the card `tab` is locked (`count` of them, and none open).
async fn all_locked(a: &Admin, tab: &str, boxes: &str) -> Result<(), String> {
    a.click(&format!("[data-testid=tab-{tab}]")).await?;
    a.wait(&format!("[data-testid=user-tab-{tab}]")).await?;
    a.settled().await?;
    let open: Vec<usize> = a.eval(&format!("[...document.querySelectorAll('[data-testid=user-tab-{tab}] {boxes}')].map(b => b.matches(':disabled') || b.getAttribute('aria-disabled') === 'true' ? 1 : 0)")).await?;
    if open.is_empty() || open.contains(&0) {
        return Err(format!("the {tab} tab has {} boxes and these are locked: {open:?}", open.len()));
    }
    Ok(())
}

/// The page of the person `id`: the address and the roles are locked, the names, the password and the status are not, there is one note, and the
/// Sessions tab has no button that needs the whole grant.
pub async fn form(a: &Admin, id: &str) -> Result<(), String> {
    a.goto(&format!("/admin/users/{id}")).await?;
    a.wait("[data-testid=user-last-name]").await?;
    a.settled().await?;
    let f: Form = a.eval(FORM).await?;
    let locked = |t: &str| f.off.get(t) == Some(&Some(true));
    let open = |t: &str| f.off.get(t) == Some(&Some(false));
    if !(locked("user-email") && open("user-password") && open("user-first-name") && open("user-last-name") && open("user-status")) {
        return Err(format!("the boxes of the person are locked as {:?}", f.off));
    }
    if f.notes != 1 || f.cut || !f.even || f.said.contains('_') || !f.said.contains("only some details") {
        return Err(format!("the note of the form: {} of them, cut off {}, boxes of one height {}, says {:?}", f.notes, f.cut, f.even, f.said));
    }
    kit::pictured(a, (1249, "person")).await?;
    kit::sized(a, 1440, 900).await?;
    all_locked(a, "roles", "[role=checkbox]").await?;
    // The boxes of this tab are locked for the same reason as those of the profile, so the note stands here too (issue #1480).
    let note = a.text("[data-testid=user-tab-roles] [data-testid=user-fields-limited]").await?;
    if note != f.said {
        return Err(format!("the Roles tab says {note:?} of its locked boxes"));
    }
    kit::pictured(a, (1480, "roles-tab")).await?;
    a.click("[data-testid=tab-sessions]").await?;
    a.wait("[data-testid=user-sessions] [data-testid=session-row]").await?;
    a.settled().await?;
    let buttons: Vec<String> = a.eval("[...document.querySelectorAll('main button')].map(b => b.innerText.trim().toLowerCase()).filter(t => t.includes('sign out') || t.includes('reset'))").await?;
    if a.count("[data-testid=reset-two-factor]").await != 0 || !buttons.is_empty() {
        return Err(format!("the Sessions tab offers {buttons:?} to a grant limited to some fields"));
    }
    Ok(())
}

/// What the settings page shows: which settings are closed, the note, and whether a box of a closed setting is open.
const SETTINGS: &str = r#"(() => {
  const closed = [...document.querySelectorAll('[data-setting][data-closed]')].map(e => e.dataset.setting);
  const open = [...document.querySelectorAll('[data-setting]:not([data-closed])')].map(e => e.dataset.setting);
  const loose = [...document.querySelectorAll('[data-setting][data-closed] :is(input, select, textarea, button)')].filter(e => !e.matches(':disabled')).length;
  const note = document.querySelector('[data-testid=settings-fields-limited]');
  return { closed, open, loose, notes: document.querySelectorAll('[data-testid=settings-fields-limited]').length, said: note ? note.innerText : '' }; })()"#;

#[derive(Deserialize)]
struct Settings {
    closed: Vec<String>,
    open: Vec<String>,
    loose: usize,
    notes: usize,
    said: String,
}

/// The settings that are locked: the default language, which the list of the grant leaves out, and the mail server, which only an administrator
/// changes whatever the list says (issue #1850).
const LOCKED: [&str; 7] = ["default_language", "smtp_host", "smtp_port", "smtp_security", "smtp_username", "smtp_password", "mail_from"];

/// The settings page: only [`LOCKED`] is locked, with one note, and the sign-in providers are not offered.
pub async fn settings(a: &Admin) -> Result<(), String> {
    a.goto("/admin/settings").await?;
    a.wait("[data-setting=project_name]").await?;
    a.settled().await?;
    let s: Settings = a.eval(SETTINGS).await?;
    if s.closed != LOCKED || !s.open.iter().any(|k| k == "project_name") || s.loose != 0 {
        return Err(format!("the settings closed are {:?}, open {:?}, boxes of a closed one still open: {}", s.closed, s.open, s.loose));
    }
    if s.notes != 1 || s.said.contains('_') || !s.said.contains("only some settings") || a.count("[data-testid=providers-card]").await != 0 {
        return Err(format!("the settings note: {} of them, says {:?}", s.notes, s.said));
    }
    kit::pictured(a, (1249, "settings")).await
}
