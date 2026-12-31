//! Signing in with a provider in the browser (issue #127): a fake OpenID provider runs on this machine (`headla-testkit`), an
//! administrator turns it on through the API, and a person who has no account signs up by pressing "Continue with Google" in a browser
//! of their own; then the signed-in administrator links the provider from the account page (the password proves it is them) and
//! unlinks it again. Nothing is left behind: the provider is turned off, the new account is deleted (also one a killed run left, before
//! the sign-up), and the count of the wrong password the step gives on purpose is forgotten, so later steps start from none (issue #729).
//! Every clean-up failure is reported together with a failed check (issue #865); what goes and how is in `providers_clean.rs`.

use super::providers_clean::{forget_wrong_try, NAMES, NEWCOMER};
use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use headla_testkit::provider_server::{FakeProvider, Person};
use serde_json::json;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::local("sign-in-providers", 394)];

/// Turn the provider on (with the fake one as its server) or off.
async fn set(t: &Target, token: &str, idp: &FakeProvider, on: bool) -> Result<(), String> {
    let body = json!({"enabled": on, "client_id": "e2e-client", "client_secret": "e2e-secret",
        "issuer": idp.base(), "signup_enabled": true, "signup_role": "editor"});
    let r = t
        .call(
            Request::new("PUT", "/auth/providers/google")
                .token(Some(token))
                .body(body),
        )
        .await;
    if r.status == 200 {
        Ok(())
    } else {
        Err(format!(
            "the provider was not saved: {} {}",
            r.status, r.text
        ))
    }
}

/// A person with no account presses the button of the provider in a browser of their own and lands signed in, with the provider
/// linked to the account that was made.
async fn sign_up(base: &str) -> Result<String, String> {
    let page = Admin::open(base).await?;
    let result = async {
        page.wait("[data-testid=sign-in-with-google]").await?;
        let separators = page.count("[data-testid=login-or]").await;
        page.click("[data-testid=sign-in-with-google]").await?;
        page.wait("[data-testid=app-header]").await?;
        page.goto("/admin/account").await?;
        page.wait("[data-testid=provider-status-google]").await?;
        let status = page.text("[data-testid=provider-status-google]").await?;
        let address: String = page.eval("location.href").await?;
        if !status.contains(NEWCOMER) || address.contains("code=") || address.contains("state=") {
            return Err(format!("the account page says \"{status}\" at {address}"));
        }
        Ok(format!("pressing the button signed a new person up and in ({separators} separator before the button), and the account page says \"{status}\""))
    }
    .await;
    page.close().await;
    result
}

/// The signed-in administrator links the provider (the password proves it is them) and unlinks it again.
async fn link_and_unlink(a: &Admin) -> Result<String, String> {
    a.goto("/admin/account").await?;
    a.wait("[data-testid=link-google]").await?;
    a.click("[data-testid=link-google]").await?;
    a.wait("[data-testid=reauth-password]").await?;
    // Issue #622: a wrong password marks the password field, as in the other dialogs that ask again.
    a.type_into("[data-testid=reauth-password]", "not my password 1")
        .await?;
    a.click("[data-testid=reauth-confirm]").await?;
    a.wait("[data-testid=reauth-password-error]").await?;
    a.set_value("[data-testid=reauth-password]", crate::password::demo())
        .await?;
    a.click("[data-testid=reauth-confirm]").await?;
    a.wait("[data-testid=unlink-google]").await?;
    let linked = a.text("[data-testid=provider-status-google]").await?;
    a.click("[data-testid=unlink-google]").await?;
    a.wait("[data-testid=reauth-password]").await?;
    a.type_into("[data-testid=reauth-password]", crate::password::demo())
        .await?;
    a.click("[data-testid=reauth-confirm]").await?;
    a.wait("[data-testid=link-google]").await?;
    Ok(format!("the administrator linked the provider (\"{linked}\") and unlinked it again, each time after the password"))
}

/// The redirect address the provider card shows is the address this page is open at, and the card warns about no other one (issue
/// #263). The closest step is `link_and_unlink`, which reads the same card's status; it does not look at the redirect address.
async fn redirect_matches(a: &Admin, base: &str) -> Result<String, String> {
    a.goto("/admin/sign-in-providers").await?;
    a.wait("[data-testid=provider-redirect-google]").await?;
    let shown = a.text("[data-testid=provider-redirect-google]").await?;
    let want = format!("{base}/auth/google/callback");
    if shown != want {
        return Err(format!("the redirect address shows \"{shown}\", the page is open at {base}"));
    }
    // The copy button is an icon with a name, and it puts the address on the clipboard (issue #263).
    let named: bool = a.eval("(() => { const b = document.querySelector('[data-testid=provider-redirect-copy-google]'); return !!b && b.innerText.trim() === '' && !!b.getAttribute('aria-label')?.trim(); })()").await?;
    if !named {
        return Err("the copy button of the redirect address is missing, or it shows text instead of an icon with a name".into());
    }
    a.click("[data-testid=provider-redirect-copy-google]").await?;
    let copied: String = a.eval("window.__copied || ''").await?;
    if copied != want {
        return Err(format!("the copy button put \"{copied}\" on the clipboard, not the redirect address"));
    }
    // The box and the copy button are as high as the inputs below them, at both widths (the same height on one line).
    let heights = "(() => { const h = s => document.querySelector(s)?.getBoundingClientRect().height ?? null; return JSON.stringify({ box: h('[data-testid=provider-redirect-google]'), copy: h('[data-testid=provider-redirect-copy-google]'), input: h('[data-testid=provider-client-id-google]') }); })()";
    let wide: String = a.eval(heights).await?;
    let wide = height_check(&wide, "1440 px", false)?;
    // At phone width the whole address is on screen: the box wraps it, it breaks only after a slash, and it does not scroll sideways.
    // The size is restored whatever the measures give, so later steps run at the desktop width (issue #433).
    a.resize(390, 844).await?;
    let measured = phone_measures(a, heights).await;
    a.resize(1440, 900).await?;
    let (clipped, breaks, narrow, fonts) = measured?;
    let narrow = height_check(&narrow, "390 px", true)?;
    let pair: Vec<String> = serde_json::from_str(&fonts).map_err(|e| format!("fonts: {e}"))?;
    if pair.len() != 2 || pair[0] != pair[1] {
        return Err(format!("the redirect address is not set in the font and size of the inputs: {fonts}"));
    }
    if clipped {
        return Err("the redirect address is cut off at 390 px".into());
    }
    if !breaks {
        return Err("the redirect address can break inside a word at 390 px (it may only break after a slash)".into());
    }
    if a.count("[data-testid=provider-address-warning-google]").await != 0 {
        return Err("the card warns about the address although the address matches the page".into());
    }
    Ok(format!("the redirect address \"{shown}\" is the address the page is open at, no warning shows, its copy button copies it, and the box, the button and the inputs are {wide} px at 1440 and {narrow} px at 390 px"))
}

/// The same admin opened under the other name of this machine (`localhost` for `127.0.0.1`, or the other way round).
fn other_origin(base: &str) -> Result<String, String> {
    match (base.split_once("://127.0.0.1"), base.split_once("://localhost")) {
        (Some((scheme, rest)), _) => Ok(format!("{scheme}://localhost{rest}")),
        (_, Some((scheme, rest))) => Ok(format!("{scheme}://127.0.0.1{rest}")),
        _ => Err(format!("the admin at {base} has no second name on this machine to open it under")),
    }
}

/// What is wrong with the look of the address warning, as one sentence; empty when nothing is.
const WARNING_FAULTS: &str = "(() => { const w = document.querySelector('[data-testid=provider-address-warning-google]'); w.scrollIntoView({block: 'center'}); const f = []; \
    if ([w, ...w.querySelectorAll('*')].some(e => e.scrollWidth > e.clientWidth + 1)) f.push('is cut off'); \
    const title = w.querySelector('.alert-title'), t = title.getBoundingClientRect(), b = title.nextElementSibling.getBoundingClientRect(); \
    if (b.top < t.bottom - 1 || Math.abs(b.left - t.left) > 1) f.push('has its title beside its text'); \
    const icon = w.querySelector('.alert-icon svg'); if (!icon || icon.getBoundingClientRect().right > t.left) f.push('has no warning icon before its title'); \
    const gap = w.getBoundingClientRect().top - document.querySelector('[data-testid=provider-redirect-google]').closest('.field').getBoundingClientRect().bottom; \
    if (gap < 16) f.push('is only ' + gap + ' px below the redirect address'); return f.join(', '); })()";

/// Opened at another origin than the redirect address, the card warns and names both addresses, and the warning is whole at both
/// widths (issue #433). The closest step is `redirect_matches`, which asserts the warning is absent; its browser is signed in at the
/// page's own origin and cannot be moved to another one, so this step signs in with a browser of its own.
async fn warns_at_another_origin(base: &str) -> Result<String, String> {
    let other = other_origin(base)?;
    let page = Admin::open(&other).await?;
    let result = async {
        page.sign_in("admin@example.com", crate::password::demo()).await?;
        page.goto("/admin/sign-in-providers").await?;
        let warning = "[data-testid=provider-address-warning-google]";
        page.wait(warning).await?;
        let text = page.text(warning).await?;
        if !text.contains(&other) || !text.contains(base) {
            return Err(format!("opened at {other}, the warning says \"{text}\", not both {other} and {base}"));
        }
        let bold: String = page.eval("[...document.querySelectorAll('[data-testid=provider-address-warning-google] strong')].map(s => s.textContent).join(' ')").await?;
        if !bold.contains(&other) || !bold.contains(base) {
            return Err(format!("the warning sets \"{bold}\" in bold, not both {other} and {base}"));
        }
        let dir = std::path::Path::new("shots/review-433");
        for (width, height) in [(1440, 900), (390, 844)] {
            page.resize(width, height).await?;
            // Whole, title above its text, a warning icon before the title, and the same gap below the redirect address as
            // between the other groups of the card (review of #433).
            let faults: String = page.eval(WARNING_FAULTS).await?;
            if !faults.is_empty() {
                return Err(format!("at {width} px the address warning: {faults}"));
            }
            let picture = dir.join(format!("provider-address-warning-{width}.png"));
            page.screenshot(&picture).await?;
            // The addresses carry the port of this run's server, so the picture leaves them out of `--compare` (issue #174).
            let addresses = "[data-testid=provider-redirect-google] .redirect-text, [data-testid=provider-address-warning-google] strong";
            match crate::masks::uncovered(&page, &picture, addresses).await? {
                (0, n) if n >= 3 => {}
                (open, n) => return Err(format!("at {width} px {open} of {n} server addresses in the picture are not masked")),
            }
        }
        Ok(format!("opened at {other}, the card warns that providers send people back to {base}"))
    }
    .await;
    page.close().await;
    result
}

/// What the redirect box looks like at phone width: cut off, breakable only after a slash, its heights, and the fonts of the box
/// and an input.
async fn phone_measures(a: &Admin, heights: &str) -> Result<(bool, bool, String, String), String> {
    let clipped: bool = a.eval("(() => { const e = document.querySelector('[data-testid=provider-redirect-google]'); return e.scrollWidth > e.clientWidth; })()").await?;
    let breaks: bool = a.eval("(() => { const e = document.querySelector('[data-testid=provider-redirect-google]'); const cut = [...e.querySelectorAll('wbr')]; return getComputedStyle(e).overflowWrap === 'normal' && getComputedStyle(e).wordBreak === 'normal' && cut.length > 0 && cut.every(w => (w.previousSibling?.textContent || '').endsWith('/')); })()").await?;
    let narrow: String = a.eval(heights).await?;
    // The address is set in the font and size of the inputs (it is not a code block).
    let fonts: String = a.eval("(() => { const f = s => { const c = getComputedStyle(document.querySelector(s)); return c.fontFamily + '|' + c.fontSize + '|' + c.fontWeight; }; return JSON.stringify([f('[data-testid=provider-redirect-google]'), f('[data-testid=provider-client-id-google]')]); })()").await?;
    Ok((clipped, breaks, narrow, fonts))
}

/// Reads the heights the page measured (`{"box":..,"copy":..,"input":..}`). On one line the box is as high as the input, within 1 px.
/// When the address wraps the box is taller than the input, and the copy button is as high as the box, so the two line up. At phone
/// width (the 44 px touch target) the input is 43 px or more (issue #263).
fn height_check(json: &str, width: &str, wrapped: bool) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("heights at {width}: {e}"))?;
    // A missing or broken measure fails: a height of 0 everywhere would otherwise pass (issue #433).
    let px = |k: &str| match v[k].as_f64() {
        Some(h) if h.is_finite() && h > 0.0 => Ok(h),
        _ => Err(format!("at {width} the {k} height of the redirect row was not measured: {json}")),
    };
    let (box_h, copy_h, input_h) = (px("box")?, px("copy")?, px("input")?);
    // Unrounded, with 1 px of tolerance, so a sub-pixel gap that rounding would hide still counts.
    let box_ok = if wrapped { box_h >= input_h - 1.0 } else { (box_h - input_h).abs() <= 1.0 };
    if !box_ok || (copy_h - box_h).abs() > 1.0 || (wrapped && input_h < 43.0) {
        return Err(format!("at {width} the redirect box is {box_h} px, its copy button {copy_h} px, the inputs {input_h} px"));
    }
    Ok(format!("{input_h:.1}"))
}

async fn run(a: &Admin, base: &str, t: &Target) -> Result<String, String> {
    let token = t.admin_token().await?;
    crate::clean::leftovers(t, &token, NAMES).await?;
    let idp = FakeProvider::start().await?;
    idp.answer_browsers_at(base);
    idp.sign_in_as(Person::new("e2e-1", NEWCOMER));
    set(t, &token, &idp, true).await?;
    let result: Result<String, String> = async {
        let up = sign_up(base).await?;
        idp.sign_in_as(Person::new("e2e-2", "someone.else@example.com"));
        let linked = link_and_unlink(a).await?;
        let shown = redirect_matches(a, base).await?;
        let warned = warns_at_another_origin(base).await?;
        Ok(format!("{up}; {linked}; {shown}; {warned}"))
    }
    .await;
    let note = forget_wrong_try(t, &token).await;
    let off = set(t, &token, &idp, false).await;
    let cleaned = crate::clean::leftovers(t, &token, NAMES).await;
    crate::clean::all(result, [off, cleaned])
        .map(|done| format!("{done}{note}"))
        .map_err(|e| format!("{e}{note}"))
}

pub(crate) async fn sign_in_providers(a: &Admin, base: &str, t: &Target, r: &mut Report) {
    match run(a, base, t).await {
        Ok(d) => r.record("sign-in-providers", true, d),
        Err(e) => r.record(
            "sign-in-providers",
            false,
            format!("{e} (at {})", a.path().await),
        ),
    }
}

/// Issue #433: a broken measure fails, and sub-pixel gaps count. No unit test read the measured heights before; the closest test is
/// the `sign-in-providers` step itself, which needs a browser to measure.
#[cfg(test)]
mod tests {
    use super::height_check;

    #[test]
    fn a_missing_or_empty_height_fails_and_the_tolerance_is_one_pixel() {
        for broken in [
            r#"{"box":0,"copy":0,"input":0}"#,
            r#"{"copy":36,"input":36}"#,
            r#"{"box":"36","copy":36,"input":36}"#,
            r#"{"box":-36,"copy":-36,"input":-36}"#,
        ] {
            let why = height_check(broken, "1440 px", false).err().unwrap_or_default();
            assert!(why.contains("box") || why.contains("redirect"), "{broken}: {why}");
        }
        assert!(height_check(r#"{"box":36,"copy":36.6,"input":36.4}"#, "1440 px", false).is_ok());
        assert!(height_check(r#"{"box":36,"copy":37.2,"input":36}"#, "1440 px", false).is_err());
        assert!(height_check(r#"{"box":66,"copy":66,"input":44}"#, "390 px", true).is_ok());
        assert!(height_check(r#"{"box":66,"copy":66,"input":42.5}"#, "390 px", true).is_err());
    }
}
