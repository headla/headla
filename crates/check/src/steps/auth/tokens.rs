//! Issue #25: make an API token on the tokens page, use it (it reads, it is
//! refused the rest), see its last use, and revoke it.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("tokens", 390)];

/// The "Signed in" role can only read: a natural role for a read-only token.
const ROLE: &str = headla::libs::core::AUTHENTICATED_ROLE;

/// Fill the dialog and make the token; returns its secret.
async fn make(a: &Admin) -> Result<String, String> {
    crate::steps::ui::hub::go(a, "nav-tokens").await?;
    a.wait("[data-testid=tokens-table]").await?;
    a.click("[data-testid=new-token]").await?;
    a.wait("[data-testid=token-modal]").await?;
    // A dialog with a field opens on that field (issue #406).
    a.wait_until(
        "the focus on the name field of the new token",
        "document.activeElement?.matches('[data-testid=token-name], [data-testid=token-name] input')",
    )
    .await?;
    a.type_into("[data-testid=token-name]", "Website build")
        .await?;
    a.choose("[data-testid=token-role]", ROLE).await?;
    a.click("[data-testid=token-create]").await?;
    a.wait("[data-testid=new-token-secret]").await?;
    let secret = a.text("[data-testid=new-token-secret]").await?;
    if !secret.starts_with("hla_") || secret.len() != 68 {
        return Err(format!("the secret looks wrong: \"{secret}\""));
    }
    Ok(secret)
}

/// The token reads, and the role's limits hold.
async fn used(t: &Target, secret: &str) -> Result<String, String> {
    let s = Some(secret);
    let read = t
        .call(Request::new("GET", "/items/site_settings").token(s))
        .await;
    let write = t
        .call(
            Request::new("POST", "/items/authors")
                .token(s)
                .body(serde_json::json!({"name": "Nobody"})),
        )
        .await;
    let users = t.call(Request::new("GET", "/users").token(s)).await;
    let nested = t
        .call(
            Request::new("POST", "/tokens")
                .token(s)
                .body(serde_json::json!({"name": "x", "role": ROLE})),
        )
        .await;
    if read.status != 200 || write.status != 403 || users.status != 403 || nested.status != 403 {
        return Err(format!(
            "read {} (want 200), write {}, users {}, new token {} (want 403 each)",
            read.status, write.status, users.status, nested.status
        ));
    }
    Ok("the token read content (200) and was refused writing, the user list and making tokens (403)".into())
}

/// The list shows the token as active with a last use; the secret is not in it.
async fn listed(a: &Admin, t: &Target, admin: &str, secret: &str) -> Result<(), String> {
    a.click("[data-testid=token-done]").await?;
    a.wait("[data-testid=token-row]").await?;
    let row = a.text("[data-testid=token-row]").await?.to_lowercase();
    for want in ["website build", "signed in", "active", "\u{2022}\u{2022}\u{2022}\u{2022}"] {
        if !row.contains(want) {
            return Err(format!("the token row does not say \"{want}\": {row}"));
        }
    }
    if row.contains("hla_") || row.contains("starts with") {
        return Err(format!("the token row shows a raw key: {row}"));
    }
    head(a).await?;
    let r = t
        .call(Request::new("GET", "/tokens").token(Some(admin)))
        .await;
    let first = &r.data()[0];
    if first["last_used"].as_str().is_none() || r.text.contains(secret) {
        return Err(format!(
            "the list has no last use, or shows the secret: {}",
            r.text
        ));
    }
    Ok(())
}

/// The head is laid out as on Roles and Users (the description right under the title, not pushed down by the buttons), and
/// "Use the API" has an icon like the other labelled header buttons (issue #438 review).
async fn head(a: &Admin) -> Result<(), String> {
    let seen: String = a
        .eval(
            "(() => { const h = document.querySelector('.page-head'), t = h.querySelector('h1').getBoundingClientRect(), s = h.querySelector('.subtitle').getBoundingClientRect(), b = document.querySelector('[data-testid=api-examples-open]'); \
             return JSON.stringify({ gap: s.top - t.bottom, icon: !!b.querySelector('svg') }); })()",
        )
        .await?;
    let v: serde_json::Value = serde_json::from_str(&seen).map_err(|e| e.to_string())?;
    if v["gap"].as_f64().unwrap_or(99.0) > 12.0 || v["icon"] != true {
        return Err(format!("the tokens head is off (description gap, icon on Use the API): {seen}"));
    }
    Ok(())
}

/// The real confirm dialog of a revoke, by keyboard only (issue #406): it opens with the focus on its close button, inside the
/// dialog; Tab passes Cancel to the action, and Enter there confirms.
async fn confirm_by_keyboard(a: &Admin) -> Result<(), String> {
    a.wait("[data-testid=confirm-modal]").await?;
    a.wait_until(
        "the focus on the close button of the confirm dialog",
        "document.activeElement?.matches('[data-testid=confirm-modal] .modal-head button')",
    )
    .await?;
    for want in ["confirm-no", "confirm-yes"] {
        a.press("Tab").await?;
        a.frames(1).await?;
        let got: String = a.eval("document.activeElement?.dataset.testid || document.activeElement?.tagName || ''").await?;
        if got != want {
            return Err(format!("Tab in the confirm dialog went to {got:?}, not {want:?}"));
        }
    }
    a.press("Enter").await
}

/// Revoke from the table; the token stops working at once.
async fn revoke(a: &Admin, t: &Target, secret: &str) -> Result<String, String> {
    a.click("[data-testid=select-all]").await?;
    a.click("[data-testid=bulk-revoke]").await?;
    confirm_by_keyboard(a).await?;
    a.wait_toast("1 token revoked").await?;
    a.wait_until(
        "the revoked status",
        "document.querySelector('[data-testid=token-row]')?.innerText.toLowerCase().includes('revoked')",
    )
    .await?;
    let after = t
        .call(Request::new("GET", "/items/site_settings").token(Some(secret)))
        .await;
    if after.status != 401
        || after.body.as_ref().map(|b| b["code"].clone()) != Some("INVALID_TOKEN".into())
    {
        return Err(format!(
            "a revoked token answered {} {}",
            after.status, after.text
        ));
    }
    Ok(
        "a revoked token is refused at once (401 INVALID_TOKEN) and the list shows it as revoked"
            .into(),
    )
}

async fn checked(a: &Admin, t: &Target) -> Result<String, String> {
    let admin = t.admin_token().await?;
    let secret = make(a).await?;
    let used = used(t, &secret).await?;
    listed(a, t, &admin, &secret).await?;
    let revoked = revoke(a, t, &secret).await?;
    Ok(format!(
        "made a token on the tokens page (name, role, secret shown once as hla_…); {used}; the list shows it active with its last use and never the secret; {revoked}"
    ))
}

pub(crate) async fn api_tokens(a: &Admin, t: &Target, r: &mut Report) {
    match checked(a, t).await {
        Ok(d) => r.record("tokens", true, d),
        Err(e) => r.record("tokens", false, format!("{e} (at {})", a.path().await)),
    }
}
