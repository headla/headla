//! The checks of the `cookie` step (cookie.rs) that renew the session with a request of their own. They are sent from a page of the same
//! origin where the admin does not run (issue #1298): the server takes each refresh token once, so such a request sent from a live page of
//! the admin could run beside a renewal of the admin itself and end the session. `crates/arch/tests/step_renewals.rs` keeps every
//! other file of the self-test from sending one. It is not a step of its own; cookie.rs runs it.

use super::cookie::fetch;
use crate::driver::Admin;

/// A file the admin serves, opened as a page: the origin and the rules for its requests are those of the admin, and no script runs.
const PLAIN_PAGE: &str = "/admin/theme-init.js";

/// Leave the admin, once it has nothing under way, for a page where it does not run.
async fn leave_the_admin(a: &Admin) -> Result<(), String> {
    a.settled().await?;
    a.goto(PLAIN_PAGE).await?;
    let scripts: usize = a.eval("document.scripts.length").await?;
    let path = a.path().await;
    if path != PLAIN_PAGE || scripts > 0 {
        return Err(format!("the admin may still run at {path} ({scripts} scripts)"));
    }
    Ok(())
}

/// The CSRF header, the Fetch Metadata and the URL are checked by the server. The admin is open and signed in again afterwards.
pub(super) async fn server_refusals(a: &Admin) -> Result<String, String> {
    leave_the_admin(a).await?;
    let json = "{method: 'POST', headers: {'Content-Type': 'application/json'}, body: '{}'}";
    let bare: String = a.eval(&fetch("/auth/refresh", json, &[])).await?;
    if !bare.starts_with("403") {
        return Err(format!(
            "refresh without the custom header answered {bare}, not 403"
        ));
    }
    let token_of = "fetch('/auth/refresh', {method: 'POST', headers: {'Content-Type': 'application/json', 'X-Headla-Csrf': '1'}, body: '{}'}).then(async r => (await r.json()).data.access_token)";
    let token: String = a.eval(token_of).await?;
    if token.is_empty() {
        return Err("refresh through the cookie gave no access token".into());
    }
    let in_url = format!("/users/me?access_token={token}");
    let url: String = a.eval(&fetch(&in_url, "{}", &[])).await?;
    let header = format!("{{headers: {{Authorization: 'Bearer {token}'}}}}");
    let bearer: String = a.eval(&fetch("/users/me", &header, &[])).await?;
    if !url.starts_with("403") || !bearer.starts_with("200") {
        return Err(format!(
            "token in the URL answered {url}, in the header {bearer}"
        ));
    }
    a.goto("/admin/").await?;
    a.wait("[data-testid=app-header]")
        .await
        .map_err(|e| format!("the admin after a renewal of the step: {e}"))?;
    Ok("refresh without the custom header got 403, with it a new access token; a token in the URL got 403 and the Bearer header 200 (sent from a page where the admin does not run)".into())
}
