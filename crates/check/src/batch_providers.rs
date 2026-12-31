//! Pictures of the screens of the sign-in providers (issue #127), taken with the other pictures of `--screenshots`: a fake provider runs
//! on this machine and three providers are turned on, so the sign-in page has its buttons, and then the sign-in page after a flow that
//! did not work and one that waits for a code, the account page (linked and not linked), the provider settings, the dialog that asks
//! for the password before a link, and the account page of a person a provider made (no password yet). Same sizes and schemes.

use crate::batch::{file, signed_in_browser, SIZES};
use crate::driver::Admin;
use crate::target::{Request, Target};
use headla_testkit::provider_server::{FakeProvider, Person};
use serde_json::json;
use std::path::Path;
use std::time::Duration;

const NEWCOMER: &str = "picture-person@example.com";

async fn put(t: &Target, token: &str, id: &str, body: serde_json::Value) -> Result<(), String> {
    let path = format!("/auth/providers/{id}");
    let r = t
        .call(Request::new("PUT", &path).token(Some(token)).body(body))
        .await;
    match r.status {
        200 => Ok(()),
        s => Err(format!("provider {id} was not saved: {s} {}", r.text)),
    }
}

/// Bring an element to the top of the page and let it settle (the card the picture is about may be below the first screen).
async fn scroll_to(a: &Admin, selector: &str) -> Result<(), String> {
    let js = format!(
        "(document.querySelector({selector:?}).scrollIntoView({{ block: 'start' }}), true)"
    );
    a.eval::<bool>(&js).await?;
    tokio::time::sleep(Duration::from_millis(700)).await;
    Ok(())
}

/// The signed-out sign-in page in the states a flow leaves it in.
async fn signed_out(base: &str, dir: &Path, dark: bool, size: (u32, u32)) -> Result<usize, String> {
    let a = Admin::open_sized(base, size.0, size.1, dark).await?;
    a.then_close(async |a| {
        for (name, path) in [
            ("login-providers", "/admin/?p=0"),
            ("login-provider-error", "/admin/?sign_in_error=refused"),
            ("login-provider-pending", "/admin/?p=1#pending=picture"),
        ] {
            a.goto(path).await?;
            a.wait("[data-testid=login-card]").await?;
            a.wait("[data-testid=sign-in-with-google], [data-testid=provider-pending]")
                .await?;
            tokio::time::sleep(Duration::from_millis(700)).await;
            a.screenshot(&file(dir, name, dark, size)).await?;
        }
        Ok(3)
    })
    .await
}

/// The administrator's pages of the providers.
async fn signed_in(base: &str, dir: &Path, dark: bool, size: (u32, u32)) -> Result<usize, String> {
    let a = signed_in_browser(base, size, dark).await?;
    a.then_close(async |a| {
        for (name, path, ready) in [
            (
                "account-providers",
                "/admin/account",
                "[data-testid=provider-card-github]",
            ),
            (
                "providers",
                "/admin/sign-in-providers",
                "[data-testid=providers-page]",
            ),
        ] {
            a.goto(path).await?;
            a.wait(ready).await?;
            scroll_to(a, ready).await?;
            a.screenshot(&file(dir, name, dark, size)).await?;
        }
        a.goto("/admin/account").await?;
        a.wait("[data-testid=link-github]").await?;
        a.click("[data-testid=link-github]").await?;
        a.wait("[data-testid=reauth-password]").await?;
        tokio::time::sleep(Duration::from_millis(500)).await;
        a.screenshot(&file(dir, "link-dialog", dark, size)).await?;
        Ok(3)
    })
    .await
}

/// A person a provider made: signed up by the button, on the account page with no password yet.
async fn made_by_provider(
    base: &str,
    dir: &Path,
    dark: bool,
    size: (u32, u32),
) -> Result<usize, String> {
    let a = Admin::open_sized(base, size.0, size.1, dark).await?;
    a.then_close(async |a| {
        a.wait("[data-testid=sign-in-with-google]").await?;
        a.click("[data-testid=sign-in-with-google]").await?;
        a.wait("[data-testid=app-header]").await?;
        a.goto("/admin/account").await?;
        a.wait("[data-testid=add-password-card]").await?;
        scroll_to(a, "[data-testid=add-password-card]").await?;
        a.screenshot(&file(dir, "account-provider-only", dark, size))
            .await?;
        Ok(1)
    })
    .await
}

/// Every picture of the providers; the number taken. The providers are turned off and the accounts made are removed after.
pub async fn take(t: &Target, base: &str, dir: &Path) -> Result<usize, String> {
    let token = t.admin_token().await?;
    let idp = FakeProvider::start().await?;
    idp.answer_browsers_at(base);
    for id in ["google", "github", "oidc"] {
        let body = json!({"enabled": true, "client_id": "picture-client", "client_secret": "picture-secret",
            "issuer": idp.base(), "signup_enabled": id == "google", "signup_role": "editor"});
        put(t, &token, id, body).await?;
    }
    let local = t
        .local()
        .ok_or("the pictures of the providers need the server in this process")?;
    sqlx::query("INSERT INTO headla_identities (user_id, provider, subject, email) SELECT id, 'google', 'picture-admin', 'admin@gmail.example' FROM headla_users WHERE email = 'admin@example.com'")
        .execute(&local.db.pool)
        .await
        .map_err(|e| e.to_string())?;
    let mut taken = 0;
    let result = async {
        for size in SIZES {
            for dark in [false, true] {
                taken += signed_out(base, dir, dark, size).await?;
                taken += signed_in(base, dir, dark, size).await?;
                // The same newcomer each time: the account made the first time is deleted so the next sign-up makes it again.
                idp.sign_in_as(Person::new("picture-1", NEWCOMER));
                taken += made_by_provider(base, dir, dark, size).await?;
                sqlx::query("DELETE FROM headla_users WHERE email = $1")
                    .bind(NEWCOMER)
                    .execute(&local.db.pool)
                    .await
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(taken)
    }
    .await;
    sqlx::query(
        "DELETE FROM headla_identities WHERE provider = 'google' AND subject = 'picture-admin'",
    )
    .execute(&local.db.pool)
    .await
    .ok();
    for id in ["google", "github", "oidc"] {
        let _ = put(t, &token, id, json!({"enabled": false})).await;
    }
    result
}
