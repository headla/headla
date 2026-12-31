//! Issue #1513: the setup offers to require two-factor sign-in for administrators. The first administrator sees one notice on their
//! start page. "Not now" keeps the answer with the project and the notice does not come back (also after a reload). "Require it" leads
//! through the person's own two-factor setup (`twofactor.rs`, `set_up`) and then switches the requirement on for the Administrator role.
//! A person who may not change roles never sees it. The demo project has answered the offer already, so the step opens it by hand and
//! puts everything back (the role without the requirement, the offer answered, the accounts removed).
//!
//! The closest step is `twofactor` (`twofactor.rs`): it sets two-factor sign-in up on the account page and a role that requires it. This
//! one needs its own account of the Administrator role and its own state of the project's setting, so it is a step of its own.
//! Pictures at 390 and 1440 px (light) go to `shots/review-1513/`.

use super::accounts::{make_user, PASSWORD};
use super::two_factor_offer_faults::{answered_meanwhile, failed_check, limited_person, off_for_good, refused, set_up_unanswered, silent_until_answered};
use crate::driver::Admin;
use crate::steps::mail::mailflows::{remove, signed_out};
use crate::target::{Request, Target};
use serde_json::json;
use std::time::Instant;

crate::steps::auto_step!("two-factor-offer", 452, |c, r| {
    let began = Instant::now();
    let Some(a) = c.admin else { return };
    let outcome = match c.target.login("admin@example.com", crate::password::demo()).await {
        Some(admin) => checked(a, c.target, &admin).await,
        None => Err("could not sign in as the administrator through the API".to_string()),
    };
    match outcome {
        Ok(d) => r.record_timed("two-factor-offer", true, d, began.elapsed()),
        Err(e) => r.record_timed("two-factor-offer", false, e, began.elapsed()),
    }
});

pub(super) const ADMIN_EMAIL: &str = "offer-admin@example.com";
const EDITOR_EMAIL: &str = "offer-editor@example.com";
pub(super) const NOTICE: &str = "[data-testid=two-factor-offer]";
pub(super) const SETTLED: &str = "[data-testid=two-factor-offer-settled]";
const STALE_EMAIL: &str = "offer-stale@example.com";

/// The notice as the person sees it: whole inside the window, one row of buttons of one height (44 px tall on a phone), no clipped text.
const LOOK: &str = r#"(() => {
  const n = document.querySelector('[data-testid=two-factor-offer]');
  const [yes, later] = ['offer-yes', 'offer-later'].map((s) => document.querySelector(`[data-testid=${s}]`));
  if (!n || !yes || !later) return { missing: true };
  const [r, y, l] = [n, yes, later].map((e) => e.getBoundingClientRect());
  const text = [...n.querySelectorAll('.alert-title, .offer-text, button')];
  return {
    inside: r.left >= 0 && r.right <= innerWidth,
    sameHeight: Math.abs(y.height - l.height) <= 1,
    tall: innerWidth > 900 || (y.height >= 44 && l.height >= 44),
    aligned: Math.abs(y.top - l.top) <= 1 && l.left >= y.right,
    whole: text.every((e) => e.scrollWidth <= e.clientWidth + 1),
    noScroll: document.scrollingElement.scrollWidth <= innerWidth,
    wrapped: [yes, later].some((b) => b.getBoundingClientRect().height > 48 && innerWidth > 900),
  };
})()"#;

/// Settings and the Administrator role through the API, with the token of a person who may change both.
pub(super) async fn put(t: &Target, token: &str, (path, body): (&str, serde_json::Value)) -> Result<(), String> {
    let r = t.call(Request::new("PATCH", path).token(Some(token)).body(body)).await;
    (r.status == 200)
        .then_some(())
        .ok_or_else(|| format!("PATCH {path}: {} {}", r.status, r.text))
}

/// The Administrator role: its id and whether it requires two-factor sign-in.
pub(super) async fn administrator(t: &Target, token: &str) -> Result<(String, bool), String> {
    let r = t.call(Request::new("GET", "/roles?limit=100").token(Some(token))).await;
    let role = r.data().as_array().and_then(|l| l.iter().find(|r| r["key"] == "administrator").cloned());
    let role = role.ok_or_else(|| format!("no Administrator role: {} {}", r.status, r.text))?;
    Ok((role["id"].as_str().unwrap_or("").to_string(), role["require_two_factor"] == true))
}

async fn answered(t: &Target, token: &str) -> bool {
    let r = t.call(Request::new("GET", "/settings").token(Some(token))).await;
    r.data()["two_factor_offer_closed"] == true
}

/// The notice looks right at `width` px (see [`LOOK`]); the facts that fail, or nothing.
async fn looks_right(a: &Admin, width: u32) -> Result<(), String> {
    let facts: serde_json::Value = a.eval(LOOK).await?;
    let bad: Vec<_> = ["inside", "sameHeight", "tall", "aligned", "whole", "noScroll"]
        .into_iter()
        .filter(|k| facts[*k] != true)
        .collect();
    if bad.is_empty() && facts["wrapped"] != true {
        return Ok(());
    }
    Err(format!("the notice looks wrong at {width} px ({bad:?}): {facts}"))
}

/// The pictures of the notice, light theme, at a phone and a wide window, each checked first.
async fn pictures(a: &Admin, name: &str) -> Result<(), String> {
    for width in [390, 1440] {
        a.resize(width, 900).await?;
        a.wait_until("the window at its new width", &format!("innerWidth === {width}")).await?;
        looks_right(a, width).await?;
        let shot = crate::env::review_shot(&format!("{name}-{width}"));
        match shot {
            Some(path) => a.screenshot(&path).await?,
            None => continue,
        }
    }
    a.resize(1280, 800).await
}

/// Sign in as `email` and open the start page.
pub(super) async fn start(a: &Admin, email: &str) -> Result<(), String> {
    signed_out(a).await?;
    a.sign_in(email, PASSWORD).await?;
    a.goto("/admin").await?;
    a.wait("[data-testid=app-main]").await
}

/// The notice is there (`shown`), or it is absent AFTER the offer check has answered: the page draws a hidden marker then, so "absent"
/// cannot pass in the moment before a late notice would come.
pub(super) async fn notice_is(a: &Admin, shown: bool, why: &str) -> Result<(), String> {
    let test = if shown {
        format!("document.querySelector('{NOTICE}') !== null")
    } else {
        format!("document.querySelector('{SETTLED}') !== null && document.querySelector('{NOTICE}') === null")
    };
    match a.wait_until(why, &test).await {
        Ok(()) => Ok(()),
        Err(e) => Err(format!("{e} (at {})", a.path().await)),
    }
}

async fn checked(a: &Admin, t: &Target, admin: &str) -> Result<String, String> {
    let (role, was) = administrator(t, admin).await?;
    if was {
        return Err("the Administrator role already requires two-factor sign-in: nothing to offer".into());
    }
    let (ma, me) = (make_user(t, admin, ADMIN_EMAIL, &["administrator"]).await, make_user(t, admin, EDITOR_EMAIL, &["editor"]).await);
    let ms = make_user(t, admin, STALE_EMAIL, &["administrator"]).await;
    let outcome = match (ma, me, ms) {
        (Ok(_), Ok(_), Ok(_)) => flow(a, t, (admin, &role)).await,
        (x, y, z) => Err(format!("could not make the accounts: {:?} {:?} {:?}", x.err(), y.err(), z.err())),
    };
    // Put everything back, whatever happened: the role without the requirement, the offer answered, the accounts removed.
    let _ = signed_out(a).await;
    let back = restore(t, admin, &role).await;
    remove(t, admin, ADMIN_EMAIL).await;
    remove(t, admin, EDITOR_EMAIL).await;
    remove(t, admin, STALE_EMAIL).await;
    let signed = a.sign_in("admin@example.com", crate::password::demo()).await;
    let done = outcome?;
    back?;
    signed?;
    Ok(done)
}

/// The role without the requirement and the offer answered, with the demo administrator's token. The server refuses that token while the
/// requirement is on (its holder has no two-factor sign-in), so [`require_it`] first switches the requirement off with the token of the person
/// who set two-factor sign-in up; an error here says that it did not.
async fn restore(t: &Target, admin: &str, role: &str) -> Result<(), String> {
    let a = t.call(Request::new("PATCH", &format!("/roles/{role}")).token(Some(admin)).body(json!({"require_two_factor": false}))).await;
    if a.status == 200 {
        return put(t, admin, ("/settings", json!({"two_factor_offer_closed": true}))).await;
    }
    Err(format!("the Administrator role was not put back: {} {}", a.status, a.text))
}

/// After "Require it" and the setup: the Administrator role requires two-factor sign-in and the offer is closed. The page writes the two
/// one after the other, so both are waited for together.
pub(super) async fn requirement_is_on(t: &Target, token: &str) -> Result<(), String> {
    let what = "the requirement on the Administrator role and the offer answered";
    let on = crate::wait::until(what, std::time::Duration::from_secs(15), || async {
        let required = administrator(t, token).await.is_ok_and(|r| r.1);
        (required && answered(t, token).await).then_some(())
    })
    .await;
    if let Err(late) = on {
        let (required, closed) = (administrator(t, token).await.map(|r| r.1), answered(t, token).await);
        return Err(format!("{late} (required {required:?}, closed {closed})"));
    }
    Ok(())
}

async fn flow(a: &Admin, t: &Target, (admin, role): (&str, &str)) -> Result<String, String> {
    // The offer is open: nobody answered it.
    put(t, admin, ("/settings", json!({"two_factor_offer_closed": false}))).await?;
    // A person who may not change roles never sees it.
    start(a, EDITOR_EMAIL).await?;
    a.wait("[data-testid=app-main]").await?;
    notice_is(a, false, "no notice for an editor").await?;
    // Neither does one who may change roles but may not give the answer.
    limited_person(a, t, admin).await?;
    not_now(a, t, admin).await?;
    // "Require it": the person's own two-factor setup first, then the requirement on the role.
    put(t, admin, ("/settings", json!({"two_factor_offer_closed": false}))).await?;
    silent_until_answered(a).await?;
    failed_check(a).await?;
    // The status of the person's own two-factor sign-in cannot be read: that is said, and is not taken for "not set up".
    refused(a, "GET /auth/2fa").await?;
    require_it(a, t, (admin, role)).await?;
    Ok("an editor saw no notice; the administrator saw it whole at 390 and 1440 px, \"Not now\" kept the answer and it did not come back after a reload; \"Require it\" led through their own two-factor setup and then put the requirement on the Administrator role; a refused save of the answer was made up for on the next start page; a person who set two-factor up themselves in the same session got the requirement at once, also when the offer had been answered meanwhile; a slow answer was waited for, a failed check was not taken for \"nothing to offer\", a refused request was said and kept the notice, and a person who may not give the answer saw no notice".into())
}

/// "Not now": nothing else changes, and the notice does not come back (also after a reload).
async fn not_now(a: &Admin, t: &Target, admin: &str) -> Result<(), String> {
    start(a, ADMIN_EMAIL).await?;
    notice_is(a, true, "the notice on the first administrator's start page").await?;
    pictures(a, "offer").await?;
    a.click("[data-testid=offer-later]").await?;
    notice_is(a, false, "the notice gone after Not now").await?;
    a.goto("/admin").await?;
    a.wait("[data-testid=app-main]").await?;
    notice_is(a, false, "no notice after a reload").await?;
    if !answered(t, admin).await || administrator(t, admin).await?.1 {
        return Err("\"Not now\" must keep the answer and leave the role as it is".into());
    }
    Ok(())
}

/// "Require it", through the person's own setup on the account page. The save of the answer is refused there, so the role requires two-factor
/// sign-in and the offer is still open; the start page then saves the answer that is missing and shows no notice.
async fn require_it(a: &Admin, t: &Target, (admin, role): (&str, &str)) -> Result<(), String> {
    let start_path = a.path().await;
    a.click("[data-testid=offer-yes]").await?;
    a.wait("[data-testid=twofactor-setup]").await?;
    if administrator(t, admin).await?.1 {
        return Err("the requirement came on before the person had two-factor sign-in".into());
    }
    // Once the requirement is on, the demo administrator's token is refused (they have no two-factor sign-in): the person who set it
    // up speaks from here on, and turns the requirement off again whatever the checks say.
    let (token, said) = set_up_unanswered(a, t).await?;
    let proved = async {
        said?;
        if !administrator(t, &token).await?.1 || answered(t, &token).await {
            return Err("a refused save of the answer on the account page must leave the role changed and the offer open".into());
        }
        follow(a, &start_path).await?;
        notice_is(a, false, "no notice on the start page once the role requires it").await?;
        requirement_is_on(t, &token).await?;
        no_requirement(t, (&token, role)).await?;
        stale_status(a, t, (&token, role)).await?;
        answered_meanwhile(a, t, (&token, role)).await
    }
    .await;
    let off = off_for_good(a, t, (&token, role)).await;
    proved?;
    off
}

/// Switch the requirement on the Administrator role off again, with the token of a person who has two-factor sign-in.
pub(super) async fn no_requirement(t: &Target, (token, role): (&str, &str)) -> Result<(), String> {
    put(t, token, (&format!("/roles/{role}"), json!({"require_two_factor": false}))).await
}

/// Go to `path` inside the open page (no reload), by the link the page shows for it.
async fn follow(a: &Admin, path: &str) -> Result<(), String> {
    let js = format!("(() => {{ const l = document.querySelector('a[href=\"{path}\"]'); if (l) l.click(); return !!l; }})()");
    match a.eval::<bool>(&js).await? {
        true => Ok(()),
        false => Err(format!("no link to {path} on {}", a.path().await)),
    }
}

/// A person who sets two-factor up on the account page by themselves, in the same session, then presses "Require it": the button reads
/// the live status, so it switches the requirement on at once and does not send them to the account page again (the old `me` said off).
/// A refused change of the role, and then of the answer, is said and keeps the notice, so they can press again. [`require_it`] switches the requirement off afterwards.
async fn stale_status(a: &Admin, t: &Target, (token, role): (&str, &str)) -> Result<(), String> {
    put(t, token, ("/settings", json!({"two_factor_offer_closed": false}))).await?;
    start(a, STALE_EMAIL).await?;
    notice_is(a, true, "the notice for a person with no two-factor sign-in yet").await?;
    let start_path = a.path().await;
    follow(a, "/admin/account").await?;
    a.wait("[data-testid=twofactor-setup]").await?;
    super::twofactor::set_up(a).await?;
    follow(a, &start_path).await?;
    notice_is(a, true, "the notice on the start page again, same session").await?;
    refused(a, &format!("PATCH /roles/{role}")).await?;
    // The role is changed and the answer is refused: the next press saves the answer that is missing (`requirement_is_on` reads both).
    refused(a, "PATCH /settings").await?;
    if !administrator(t, token).await?.1 || answered(t, token).await {
        return Err("a refused save of the answer must leave the role changed and the offer open".into());
    }
    a.click("[data-testid=offer-yes]").await?;
    requirement_is_on(t, token).await?;
    if a.path().await.ends_with("/account") {
        return Err("\"Require it\" sent a person who has two-factor sign-in to the account page".into());
    }
    notice_is(a, false, "the notice gone once the requirement is on").await
}
