//! What the sign-in page says to a person who is refused, for the step `role-admin-switch` (issues #1252 and #1334): one reason at a time,
//! the right one for each way in, gone when a new sign-in starts, and no box marked as wrong when the password is right.

use super::role_admin_switch::{MEMBER, SIZES};
use crate::driver::Admin;
use crate::steps::auth::accounts::PASSWORD;
use crate::steps::ui::faults::measured;
use crate::target::{Request, Target};
use serde_json::json;
use std::path::Path;

const SENTENCE: &str = "This account may not use the admin.";
/// What to do when a provider's sign-in is refused for another reason than the switch.
const ADVICE: &str = "This account cannot sign in this way. Ask an administrator for an invitation, or sign in to your account first and link the provider from your account page.";

/// Every reason on the sign-in page, in order: the test id and the words of each.
const REASONS: &str = "[...document.querySelectorAll('[data-testid=login-card] .auth-error')].map(e => [e.dataset.testid, e.innerText.trim()])";

/// The page says `words` in the one alert `testid`, and nothing else.
async fn says(m: &Admin, testid: &str, words: &str) -> Result<(), String> {
    m.wait(&format!("[data-testid={testid}]")).await?;
    let said: Vec<[String; 2]> = m.eval(REASONS).await?;
    if said != [[testid.to_string(), words.to_string()]] {
        return Err(format!("the sign-in page says {said:?}, not only {words:?} in {testid}"));
    }
    Ok(())
}

/// A provider's sign-in comes back refused: because of the switch, or for another reason, which keeps its advice. The page stays on the
/// second one.
pub(super) async fn provider_refusals(m: &Admin, dir: &Path) -> Result<String, String> {
    m.goto("/admin/?sign_in_error=no_admin").await?;
    says(m, "provider-return-error", SENTENCE).await?;
    m.goto("/admin/?sign_in_error=refused").await?;
    says(m, "provider-return-error", ADVICE).await?;
    shoot(m, dir, "sign-in-provider-refused", "provider-return-error").await?;
    Ok("a provider's sign-in refused by the switch says so, and any other refusal says what to do".into())
}

/// A member signs in with the switch off, on the page that still says why a provider's sign-in was refused: only the new reason is left,
/// no box is marked, and the API still lets them in.
pub(super) async fn refused_sign_in(m: &Admin, t: &Target, dir: &Path) -> Result<String, String> {
    m.type_into("[data-testid=login-email]", MEMBER).await?;
    m.type_into("[data-testid=login-password]", PASSWORD).await?;
    m.click("[data-testid=login-submit]").await?;
    says(m, "login-error", SENTENCE).await?;
    let marked = m.count("[data-testid=login-card] .invalid, [data-testid=login-card] [aria-invalid=true]").await;
    if marked > 0 || m.count("[data-testid=app-header]").await > 0 {
        return Err(format!("a refused member with the right password sees {marked} boxes marked as wrong"));
    }
    shoot(m, dir, "sign-in-refused", "login-error").await?;
    let api = t.call(Request::new("POST", "/auth/login").body(json!({"email": MEMBER, "password": PASSWORD}))).await;
    if api.status != 200 {
        return Err(format!("the API refuses the member too: {} {}", api.status, api.text));
    }
    Ok("a refused member reads one reason, no box is marked, and the API lets them in (200)".into())
}

/// A member signed in, then the switch is turned off: a new page load is refused at the renewal and says why. The address says
/// nothing, so only the renewal can have left the reason.
pub(super) async fn renewal_refused(m: &Admin, dir: &Path) -> Result<String, String> {
    m.goto("/admin/").await?;
    says(m, "provider-return-error", SENTENCE).await?;
    shoot(m, dir, "sign-in-renewal-refused", "provider-return-error").await?;
    Ok("a session refused when the page is loaded goes to the sign-in page, which says why".into())
}

/// The same with a new session, at an address that also says a provider's sign-in was refused: one alert, not two.
pub(super) async fn renewal_refused_beside_an_address(m: &Admin) -> Result<String, String> {
    m.goto("/admin/?sign_in_error=no_admin").await?;
    says(m, "provider-return-error", SENTENCE).await?;
    Ok("beside an address that says the same, it is said once".into())
}

/// The reason is whole at every width: no horizontal scroll and no cut-off text.
async fn shoot(a: &Admin, dir: &Path, name: &str, testid: &str) -> Result<(), String> {
    let look = format!(
        "(() => {{ const e = document.querySelector('[data-testid={testid}]'); if (!e) return ['no sentence']; const out = []; \
         if (e.scrollWidth > e.clientWidth + 1) out.push('the sentence is cut off'); \
         if (document.documentElement.scrollWidth > innerWidth) {{ const w = [...document.querySelectorAll('body *')].filter(x => x.getBoundingClientRect().right > innerWidth + 1).slice(0, 3).map(x => x.tagName + '.' + x.className + '#' + (x.dataset.testid || '') + ' right ' + Math.round(x.getBoundingClientRect().right)); out.push(`the page scrolls sideways (${{document.documentElement.scrollWidth}} of ${{innerWidth}}): ${{w.join(', ')}}`); }} \
         if (e.getBoundingClientRect().left < 0 || e.getBoundingClientRect().right > innerWidth) out.push('the sentence leaves the window'); return out; }})()"
    );
    measured::light_shots_at(a, dir, name, &look, &SIZES).await?;
    a.resize(1440, 900).await
}
