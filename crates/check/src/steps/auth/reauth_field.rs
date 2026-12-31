//! Issue #622: the dialog that asks for the password or a code again marks the field the server names, and an error that names
//! no field (a rate limit) goes to the general alert box and marks no field.
//!
//! Issue #755: each refusal is said once in the assertive live region (a second identical one is said again, typing a code says nothing),
//! no error box has its own alert role, and the two-factor off form marks the field the server names.
//!
//! Issue #733: the rate limit is the server's own (the person's free wrong tries, then one more), not a hand-written answer, and
//! each check is reported under its own name.
//!
//! The closest step is `sessions` (accounts.rs, `wrong_password`): it opens the same dialog but without two-factor sign-in, and
//! the file is at the 300-line limit. Two-factor setup comes from `twofactor.rs` (`set_up`).

use super::accounts::{make_user, PASSWORD};
use super::reauth_lift::lift;
use crate::driver::Admin;
use crate::steps::mail::mailflows::{remove, signed_out};
use crate::target::{Request, Target};
use headla::libs::core::PER_EMAIL;
use headla::libs::services::auth::REAUTH_SCOPE;

crate::steps::auto_step!("reauth-field", 441, |c, r| {
    let Some(a) = c.admin else { return };
    let mut failed = Vec::new();
    for (name, outcome) in checked(a, c.target).await {
        match outcome {
            Ok(d) => r.record(name, true, d),
            Err(e) => {
                failed.push(name);
                r.record(name, false, e);
            }
        }
    }
    // The report expects a result under the step's own name: it says which of the checks above failed.
    match failed.as_slice() {
        [] => r.record("reauth-field", true, format!("every check passed: {}, {CLEANED}", CHECKS.join(", "))),
        names => r.record("reauth-field", false, format!("failed: {}", names.join(", "))),
    }
});

/// The checks of the step, in the order they run, each reported under its own name.
const CHECKS: [&str; 3] = [
    "a_wrong_password_with_a_code_marks_the_password",
    "an_error_without_a_field_marks_no_field",
    "the_two_factor_off_form_marks_the_password",
];
/// The clean-up (the account removed, the lock lifted and proven gone, the administrator signed in again), reported apart; on
/// a remote server it says that the browser's address is still counted (issue #852).
const CLEANED: &str = "reauth_field_cleans_up";

type Outcome = Result<String, String>;

const EMAIL: &str = "reauth-field@example.com";
const WRONG_PASSWORD: &str = "That is not your password.";
/// What the server says when the person's first lock (one minute) is reached.
const LIMITED_TEXT: &str = "Too many attempts. Try again in 1 minute.";

/// How many boxes of the dialog (the password, the code boxes) are marked invalid.
const MARKED: &str = "document.querySelectorAll('[data-testid=reauth-modal] [aria-invalid=true]').length";
const PASSWORD_MARKED: &str =
    "document.querySelector('[data-testid=reauth-password]').getAttribute('aria-invalid') === 'true'";
const CODE_MARKED: &str =
    "document.querySelectorAll('[data-testid^=reauth-code][aria-invalid=true]').length";

/// Every check with the same outcome (a set-up that failed before any check ran).
fn every(e: &str) -> Vec<(&'static str, Outcome)> {
    CHECKS.iter().chain([&CLEANED]).map(|n| (*n, Err(e.to_string()))).collect()
}

async fn checked(a: &Admin, t: &Target) -> Vec<(&'static str, Outcome)> {
    let Some(admin) = t.login("admin@example.com", crate::password::demo()).await else {
        return every("no admin token");
    };
    let id = match make_user(t, &admin, EMAIL, &["editor"]).await {
        Ok(id) => id,
        Err(e) => return every(&e),
    };
    let (mut done, address) = flow(a, t, &admin, &id).await;
    // A dialog left open (a failed check) covers the sign-out button: load the page again first.
    let _ = a.goto("/admin/account").await;
    let back = signed_out(a).await;
    remove(t, &admin, EMAIL).await;
    // Issue #852: a lift that fails (no address on a local server, a lock still there) fails the clean-up; the administrator
    // is signed in again all the same, so the steps after this one run.
    let limiter = t.local().map(|local| local.services.auth.limiter());
    let lifted = lift(limiter.as_deref(), REAUTH_SCOPE, address.as_deref(), &id).await;
    let cleaned = match back {
        Ok(()) => a.sign_in("admin@example.com", crate::password::demo()).await.and(lifted),
        Err(e) => Err(e),
    };
    done.push((CLEANED, cleaned));
    done
}
/// The address the browser's requests come from, as the server records it in the person's sessions.
async fn browser_address(t: &Target, admin: &str, id: &str) -> Option<String> {
    let r = t.call(Request::new("GET", &format!("/users/{id}/sessions")).token(Some(admin))).await;
    let list = r.data().as_array()?;
    list.iter().find_map(|s| s["ip_address"].as_str().map(String::from))
}

/// Sign in as the person, turn two-factor sign-in on and open the dialog; then run the checks. Also gives the browser's address.
async fn flow(a: &Admin, t: &Target, admin: &str, id: &str) -> (Vec<(&'static str, Outcome)>, Option<String>) {
    if let Err(e) = opened(a).await {
        let at = format!("{e} (at {})", a.path().await);
        return (every(&at).into_iter().take(CHECKS.len()).collect(), browser_address(t, admin, id).await);
    }
    let address = browser_address(t, admin, id).await;
    let first = at(a, wrong_password_with_code(a).await).await;
    // The second check counts on the two wrong tries of the first one.
    let second = match first {
        Ok(_) => at(a, error_without_field(a).await).await,
        Err(_) => Err("not run: the check before it failed".into()),
    };
    let third = at(a, two_factor_off_form(a).await).await;
    (CHECKS.into_iter().zip([first, second, third]).collect(), address)
}

/// A failed check says where the browser was.
async fn at(a: &Admin, outcome: Outcome) -> Outcome {
    match outcome {
        Ok(d) => Ok(d),
        Err(e) => Err(format!("{e} (at {})", a.path().await)),
    }
}

async fn opened(a: &Admin) -> Result<(), String> {
    signed_out(a).await?;
    a.sign_in(EMAIL, PASSWORD).await?;
    a.goto("/admin/account").await?;
    a.wait("[data-testid=sessions-card]").await?;
    // The setup leaves the person on the account page with two-factor sign-in on.
    let _ = super::twofactor::set_up(a).await?;
    a.goto("/admin/account").await?;
    a.wait("[data-testid=sessions-card]").await?;
    a.click("[data-testid=signout-everywhere]").await?;
    a.wait("[data-testid=reauth-code-0]").await
}

/// A code typed with a wrong password: the server names `password`, so only the password is marked. The dialog's text names the
/// code it offers (issue #791).
async fn wrong_password_with_code(a: &Admin) -> Result<String, String> {
    let text = a.text("[data-testid=reauth-modal] p").await?;
    if !text.contains("or a code from your authenticator app, to confirm it's you.") {
        return Err(format!("the dialog offers a code but its text does not name it: \"{text}\""));
    }
    a.paste_code("reauth-code", "123456").await?;
    a.type_into("[data-testid=reauth-password]", "not my password 1")
        .await?;
    a.watch_said().await?;
    a.click("[data-testid=reauth-confirm]").await?;
    a.wait("[data-testid=reauth-password-error]").await?;
    a.expect_said(&[WRONG_PASSWORD]).await?;
    // Changing the code says nothing; the same refusal again is said again, once.
    a.paste_code("reauth-code", "654321").await?;
    a.click("[data-testid=reauth-confirm]").await?;
    a.expect_said(&[WRONG_PASSWORD, WRONG_PASSWORD]).await?;
    let (password, code) = (
        a.eval::<bool>(PASSWORD_MARKED).await?,
        a.eval::<usize>(CODE_MARKED).await?,
    );
    if !password || code != 0 {
        return Err(format!(
            "a wrong password with a code: password marked {password}, {code} code boxes marked (want true, 0)"
        ));
    }
    if a.count("[data-testid=reauth-error]").await != 0 {
        return Err("a refusal that names the password also showed the general alert".into());
    }
    Ok("with two-factor sign-in on, a wrong password next to a typed code marked the password and not the code, and each refusal was said once".into())
}

/// Wrong passwords up to the person's lock: the free tries, each refused under the password and said once (the last one sets
/// the lock, issue #749). The first check gave two of them.
async fn reach_the_lock(a: &Admin) -> Result<usize, String> {
    let tries = usize::try_from(PER_EMAIL.free).map_err(|e| e.to_string())?;
    for n in 3..=tries {
        a.click("[data-testid=reauth-confirm]").await?;
        let said = format!("(window.__said || []).length >= {n}");
        a.wait_until(&format!("wrong try {n} said"), &said).await?;
    }
    if a.count("[data-testid=reauth-error]").await != 0 {
        return Err(format!("the general alert showed before the lock, within {tries} wrong tries"));
    }
    Ok(tries)
}

/// A rate limit names no field: the server's own 429 (reached by wrong tries, issue #733) shows in the alert box, and no field
/// of the dialog is marked.
async fn error_without_field(a: &Admin) -> Result<String, String> {
    let tries = reach_the_lock(a).await?;
    a.click("[data-testid=reauth-confirm]").await?;
    a.wait("[data-testid=reauth-error]").await?;
    let (said, role) = (
        a.text("[data-testid=reauth-error]").await?,
        a.eval::<String>("document.querySelector('[data-testid=reauth-error]').getAttribute('role') || ''")
            .await?,
    );
    let marked = a.eval::<usize>(MARKED).await?;
    if said.trim() != LIMITED_TEXT || !role.is_empty() || marked != 0 {
        return Err(format!(
            "the server's 429 showed \"{said}\" (role \"{role}\"), {marked} fields marked (want \"{LIMITED_TEXT}\", no role of its own, 0)"
        ));
    }
    let alerts = a.count("[data-testid=reauth-modal] [role=alert]").await;
    if alerts != 0 {
        return Err(format!("the dialog has {alerts} region(s) with an alert role of their own"));
    }
    let mut want = vec![WRONG_PASSWORD; tries];
    want.push(LIMITED_TEXT);
    a.expect_said(&want).await?;
    if a.count("[data-testid=reauth-password-error]").await != 0 {
        return Err("a 429 showed a password error".into());
    }
    if let Some(path) = crate::env::review_shot("reauth-error-general") {
        a.screenshot(&path).await?;
    }
    Ok(format!("after {tries} wrong passwords the server's 429 showed \"{LIMITED_TEXT}\" in the dialog's alert box, marked no field and was said once"))
}

/// Are the password's error and the code's "Use a recovery code instead" one font size, with their text on one line on a wide window?
const FEEDBACK_EVEN: &str = "(() => { const err = document.querySelector('[data-testid=tf-password-error]'), sw = document.querySelector('.tf-fields .code-switch'); \
    if (!err || !sw) return false; const r = document.createRange(); r.selectNodeContents(sw); const t = r.getBoundingClientRect(); \
    return getComputedStyle(err).fontSize === getComputedStyle(sw).fontSize && (innerWidth <= 900 || Math.abs(err.getBoundingClientRect().top - t.top) <= 2); })()";
/// Issue #791 (look review): side by side, the password and the code share the top line of their labels and of their boxes, and the
/// password's error and the recovery-code link start on one line; on a phone, where they stack, the link is as close to the box under it
/// as the other groups of the form (at most 24 px from its words to the box).
const OFF_FORM_LINES: &str = r#"(() => {
  const r = (s) => document.querySelector(s)?.getBoundingClientRect();
  const card = '[data-testid=two-factor-card] ';
  const [labels, box, pin, err, link, others] = [card + '.grid-2 .label', '[data-testid=tf-password]', '[data-testid=tf-code-0]',
    '[data-testid=tf-password-error]', '[data-testid=tf-code-switch]', '[data-testid=tf-end-others]'].map((s, i) =>
    i === 0 ? [...document.querySelectorAll(s)].map((e) => e.getBoundingClientRect()) : r(s));
  if (labels.length !== 2 || !box || !pin || !err || !link || !others) return 'a part is missing';
  const words = document.querySelector('[data-testid=tf-code-switch]');
  const range = document.createRange(); range.selectNodeContents(words); const w = range.getBoundingClientRect();
  // #914: the password box and the code boxes are one height, and the recovery-code link is as near the code boxes as the password's error is
  // to its box (a few px of slack for the touch target's own padding).
  const frame = document.querySelector('[data-testid=tf-password]').closest('.field-box').getBoundingClientRect();
  if (Math.abs(frame.height - pin.height) > 1) return `the password box is ${Math.round(frame.height)} px high, the code boxes ${Math.round(pin.height)}`;
  if (w.top - pin.bottom > err.top - box.bottom + 8) return `the link is ${Math.round(w.top - pin.bottom)} px under the code boxes, the error ${Math.round(err.top - box.bottom)} px under its box`;
  if (labels[1].top > labels[0].bottom) return others.top - w.bottom <= 24 ? 'ok'
    : `stacked: ${Math.round(others.top - w.bottom)} px from the link's words to the box under it`;
  const boxTop = document.querySelector('[data-testid=tf-password]').closest('.field-box').getBoundingClientRect().top;
  const bad = [['labels', labels[0].top, labels[1].top], ['boxes', boxTop, pin.top], ['error and link', err.top, link.top]]
    .filter(([, x, y]) => Math.abs(x - y) > 2).map(([n, x, y]) => `${n} at ${Math.round(x)} and ${Math.round(y)}`);
  return bad.length ? bad.join(', ') : 'ok';
})()"#;

/// #914: "Make new recovery codes" and "Turn off" stand on one row on a wide window (one top, no wrapping); stacked on a phone, the gap
/// between them is the gap between the lower one and the note under it.
const BUTTON_ROW: &str = "(() => { const r = s => document.querySelector(`[data-testid=${s}]`)?.getBoundingClientRect(); const [a, b, n] = ['tf-new-codes', 'tf-disable', 'tf-disable-note'].map(r); \
  if (!a || !b || !n) return 'a button or the note is missing'; \
  if (innerWidth > 900) return Math.abs(a.top - b.top) <= 1 && Math.abs(a.height - b.height) <= 1 ? 'ok' : `the buttons stand on two rows (tops ${Math.round(a.top)} and ${Math.round(b.top)})`; \
  const g = b.top - a.bottom, h = n.top - b.bottom; return Math.abs(g - h) <= 1 ? 'ok' : `the gap between the buttons is ${Math.round(g)} px, the gap under them ${Math.round(h)} px`; })()";

/// The off form of two-factor sign-in on the account page: a wrong password marks the password box and is said once (before this it was a toast only).
async fn two_factor_off_form(a: &Admin) -> Result<String, String> {
    a.goto("/admin/account").await?;
    a.wait("[data-testid=tf-disable]").await?;
    a.type_into("[data-testid=tf-password]", "not my password 2").await?;
    a.paste_code("tf-code", "123456").await?;
    a.watch_said().await?;
    a.click("[data-testid=tf-disable]").await?;
    a.wait("[data-testid=tf-password-error]").await?;
    a.expect_said(&[WRONG_PASSWORD]).await?;
    let (password, code) = (
        a.eval::<bool>("document.querySelector('[data-testid=tf-password]').getAttribute('aria-invalid') === 'true'").await?,
        a.eval::<usize>("document.querySelectorAll('[data-testid^=tf-code][aria-invalid=true]').length").await?,
    );
    if !password || code != 0 {
        return Err(format!("the off form: password marked {password}, {code} code boxes marked (want true, 0)"));
    }
    if a.count("[data-testid=two-factor-card] [role=alert], [data-testid=two-factor-card] [aria-live]").await != 0 {
        return Err("the two-factor card has an error region of its own".into());
    }
    // The picture of the card with the marked field, light theme, at a wide window and a phone width.
    for (width, height) in [(1440, 900), (390, 844)] {
        a.resize(width, height).await?;
        a.eval::<bool>("(document.querySelector('[data-testid=tf-password-error]').scrollIntoView({ block: 'center' }), true)").await?;
        a.settled().await?;
        // Review round 3 of #29: the password's error and the code's link are one size, and on a wide window they start on one line.
        let even: bool = a.eval(FEEDBACK_EVEN).await?;
        if !even {
            return Err(format!("at {width} px the password's error and the code's link differ in size or line"));
        }
        let lines = a.eval::<String>(OFF_FORM_LINES).await?;
        if lines != "ok" {
            return Err(format!("the off form at {width} px: {lines}"));
        }
        let row = a.eval::<String>(BUTTON_ROW).await?;
        if row != "ok" {
            return Err(format!("the buttons of the two-factor card at {width} px: {row}"));
        }
        super::reauth_layout::holds(a, width).await?;
        if let Some(path) = crate::env::review_shot(&format!("two-factor-off-refused-{width}")) {
            a.screenshot(&path).await?;
        }
    }
    a.resize(1280, 800).await?;
    Ok("the off form of two-factor sign-in marked the password, not the code, and said the refusal once".into())
}
