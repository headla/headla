//! Settings > Appearance: a custom picture on the left shows on the sign-in page.

use crate::driver::Admin;
use crate::report::Report;
use crate::steps::ui::a11y::SIGNED_OUT;

/// The shortest password this step saves as the project's rule, the longest any step sets: the fixed passwords of the other steps
/// are at least this long, so they still work when this step stops before it puts the rule back (issue #446).
pub(crate) const LONGEST_RULE: usize = 20;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("appearance", 380)];

/// Settings: the default language (a dropdown of the admin's languages) and the shortest password save and load; a password rule
/// that is too short shows the problem's message.
async fn project_card(a: &Admin) -> Result<(), String> {
    crate::steps::ui::hub::go(a, "nav-settings").await?;
    a.wait_loaded("[data-testid=project-card]").await?;
    a.set_value("[data-testid=password-length-input]", "5")
        .await?;
    a.click("[data-testid=project-save]").await?;
    a.wait_toast("between 15 and 128").await?;
    a.set_value("[data-testid=password-length-input]", "15")
        .await?;
    lock_refused(a).await?;
    a.choose("[data-testid=language-input]", "ar").await?;
    a.set_value("[data-testid=password-length-input]", &LONGEST_RULE.to_string())
        .await?;
    a.click("[data-testid=project-save]").await?;
    a.wait_toast("Settings saved").await?;
    a.reload().await?;
    a.wait_until(
        "the saved settings after a refresh",
        &format!(
            "document.querySelector('[data-testid=language-input]')?.innerText.includes('العربية') \
             && document.querySelector('[data-testid=password-length-input]')?.value === '{LONGEST_RULE}'"
        ),
    )
    .await?;
    a.choose("[data-testid=language-input]", "en").await?;
    a.set_value("[data-testid=password-length-input]", "15")
        .await?;
    a.click("[data-testid=project-save]").await?;
    a.wait_toast("Settings saved").await
}

/// A lock setting that is not a whole number is sent as typed and the server's message shows (review of issue #412: it used to
/// be dropped, so Save seemed to work and the old value stayed); the box is then put back as it was.
async fn lock_refused(a: &Admin) -> Result<(), String> {
    let field = "[data-testid=lock-failures-input]";
    let was: String = a
        .eval(&format!("document.querySelector('{field}')?.value ?? ''"))
        .await?;
    a.set_value(field, "-1").await?;
    a.click("[data-testid=project-save]").await?;
    a.wait_toast("whole number").await?;
    a.set_value(field, &was).await
}

/// Sign out while the public appearance data is held back (issue #375): the sign-in page draws no form before it knows the side of
/// the picture. A form drawn first jumped to the right when the data came; on a slow build machine the click into the email field
/// then landed on the picture, the sign-in failed and every later step found the sign-in page instead of the admin.
async fn sign_out_without_a_jump(a: &Admin) -> Result<(), String> {
    let mut held = a.hold("/settings").await?;
    a.click("[data-testid=sign-out]").await?;
    if !a.one_held(&mut held).await {
        a.let_go(held).await;
        return Err("the sign-in page did not ask for its appearance".into());
    }
    // The page has drawn the form, or the empty page that waits for the appearance, and then some more frames: only the held
    // appearance is missing.
    let shown = a
        .wait_until(
            "the sign-in form or the page that waits for the appearance",
            "!!document.querySelector('[data-testid=login-email], [data-testid=login-loading]')",
        )
        .await;
    let drawn = a.frames(10).await;
    let early = a.count("[data-testid=login-email]").await;
    // What the accessibility and phone sweeps wait for must not be on this empty page, or they measure it instead of the form (issue #1165).
    let mut mistaken = vec![];
    for (path, form) in SIGNED_OUT {
        if a.count(form).await > 0 {
            mistaken.push(format!("{form} ({path})"));
        }
    }
    a.let_go(held).await;
    shown.and(drawn)?;
    if early > 0 {
        return Err("the sign-in form was drawn before the appearance came, so it moves when the picture takes its side".into());
    }
    if !mistaken.is_empty() {
        return Err(format!("the empty page that waits for the appearance is taken for a drawn form by {}", mistaken.join(" and ")));
    }
    a.wait("[data-testid=login-page]").await
}

/// Open the sign-in page while the public appearance data never comes (issue #1165): after a few seconds the form is there with the default
/// look, and an answer that comes later does not move it. Before, the page stayed empty and nobody could sign in.
async fn form_without_an_answer(a: &Admin) -> Result<(), String> {
    const LOOK: &str = "(() => { const f = document.querySelector('[data-testid=login-form-panel]').getBoundingClientRect(); \
        return [f.left, !!document.querySelector('[data-testid=login-art]')].join(' '); })()";
    let mut held = a.hold("/settings").await?;
    let shown = async {
        a.goto("/admin/").await?;
        if !a.one_held(&mut held).await {
            return Err("the sign-in page did not ask for its appearance".into());
        }
        a.wait("[data-testid=login-email]").await?;
        a.settled().await?;
        for (w, h) in [(390, 844), (1440, 900)] {
            a.resize(w, h).await?;
            a.settled().await?;
            a.screenshot(&std::path::PathBuf::from(format!("shots/review-1165/sign-in-no-answer-{w}.png"))).await?;
        }
        a.eval::<String>(LOOK).await
    }
    .await;
    a.let_go(held).await;
    a.frames(10).await?;
    let (shown, after) = (shown?, a.eval::<String>(LOOK).await?);
    a.resize(1280, 800).await?;
    match (shown.as_str(), after.as_str()) {
        ("0 true", "0 true") => Ok(()),
        _ => Err(format!("without an answer the sign-in page is not the default look, or moved when the answer came late: {shown:?}, then {after:?}")),
    }
}

/// After signing in again the admin stays signed in, and its session can still be renewed: requests the save had started with the
/// session that was signed out could be answered after the new sign-in, and a refused renewal among them cleared the new session's
/// refresh cookie, so the next renewal failed and a later step began on the sign-in page (issue #550). Loading the page again once it is
/// still shows a cleared cookie at once, not only after the access token runs out: the admin starts with the cookie alone and renews the
/// session itself. The step sends no renewal of its own, which could run beside one of the admin and end the session (issue #1230).
async fn stays_signed_in(a: &Admin) -> Result<(), String> {
    a.settled().await?;
    if a.count("[data-testid=login-email]").await > 0 || a.count("[data-testid=app-header]").await == 0 {
        return Err("the sign-in page showed again right after signing in: the new session was ended".into());
    }
    a.goto("/admin/").await?;
    a.wait_loaded("[data-testid=app-header]")
        .await
        .map_err(|e| format!("after signing in again the session could not be renewed by a reload (its refresh cookie was cleared): {e}"))
}

/// Settings > Appearance: a custom picture on the left shows on the sign-in page.
/// The default language, shortest password and sign-in picture it saves are put back however it ends, and a failed step leaves
/// the admin page loaded again and signed in (issue #463).
pub(crate) async fn appearance(a: &Admin, t: &crate::target::Target, r: &mut Report) {
    let checked = super::kept::kept_page(t, a, async {
        project_card(a).await?;
        a.wait_loaded("[data-testid=appearance-card]").await?;
        a.set_value("[data-testid=signin-image-url]", "/admin/brand/headla-mark-white.svg").await?;
        a.choose("[data-testid=signin-image-side]", "left").await?;
        a.click("[data-testid=project-save]").await?;
        a.wait_toast("Settings saved").await?;
        sign_out_without_a_jump(a).await?;
        if let Err(e) = a.wait_until("the custom picture", "(() => { const i = document.querySelector('[data-testid=login-picture]'); return !!i && i.getAttribute('src') === '/admin/brand/headla-mark-white.svg' && i.complete && i.naturalWidth > 0; })()").await {
            let seen: String = a
                .eval("(() => { const i = document.querySelector('[data-testid=login-picture]'); return i ? [i.getAttribute('src'), i.complete, i.naturalWidth].join(' ') : 'no picture'; })()")
                .await
                .unwrap_or_default();
            return Err(format!("{e}; picture is {seen}"));
        }
        let left: bool = a
            .eval(
                "(() => { const f = document.querySelector('[data-testid=login-form-panel]').getBoundingClientRect(); \
                 const p = document.querySelector('[data-testid=login-picture-panel]').getBoundingClientRect(); \
                 return p.left === 0 && f.left >= p.right - 1; })()",
            )
            .await?;
        if !left {
            return Err("the picture is not on the left".into());
        }
        form_without_an_answer(a).await?;
        a.sign_in("admin@example.com", crate::password::demo()).await?;
        stays_signed_in(a).await?;
        Ok::<_, String>("saved the default language (chosen from the dropdown of the admin's languages) and the shortest password in Settings (a password rule that was too short showed the problem's message) and kept them after a refresh; set /admin/brand/headla-mark-white.svg on the left in Settings > Sign-in page and saved it with the page's one Save; after signing out the sign-in page drew no form while its appearance was held back (so the form does not jump) and then showed the picture on the left, loaded before sign-in from the public appearance data; with no answer about the appearance the form came with the default look after a few seconds and stayed there; signed in again, the admin stayed signed in once the page was still and also after a reload, which renews the session with its cookie alone".to_string())
    })
    .await;
    match checked {
        Ok(d) => r.record("appearance", true, d),
        Err(e) => r.record("appearance", false, e),
    }
}

#[cfg(test)]
#[path = "appearance_tests.rs"]
mod tests;
