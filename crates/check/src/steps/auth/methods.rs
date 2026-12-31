//! The sign-in methods in the admin (issue #202): the sign-in page draws the methods the server lists (`GET /auth/methods`) with the
//! view of each, the password form is the one it always was, the account page has the card of the password method, and the
//! components gallery shows the view of every method. The signed-out page is a second browser, so the signed-in one is not
//! disturbed.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use serde_json::Value;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("sign-in-methods", 393)];

/// The id and the flow of every method the page drew, as `id:flow` joined with commas.
const DRAWN: &str = "[...document.querySelectorAll('[data-testid=login-methods] [data-flow]')].map(e => e.dataset.testid.replace('sign-in-', '') + ':' + e.dataset.flow).join(',')";

/// What the server lists, as `id:flow` joined with commas.
async fn listed(t: &Target) -> String {
    let answer = t.call(Request::new("GET", "/auth/methods")).await;
    let list: Vec<String> = answer
        .data()
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| {
            format!(
                "{}:{}",
                m["id"].as_str().unwrap_or(""),
                m["flow"].as_str().unwrap_or("")
            )
        })
        .collect();
    list.join(",")
}

/// The signed-out sign-in page: one view for each method of the list, the password form among them, no "or" for one method.
async fn signed_out(base: &str, t: &Target) -> Result<String, String> {
    let page = Admin::open(base).await?;
    let result = async {
        page.wait("[data-testid=login-methods]").await?;
        page.wait("[data-testid=sign-in-password] [data-testid=login-email]").await?;
        let drawn: String = page.eval(DRAWN).await?;
        let want = listed(t).await;
        let form = page.count("[data-testid=sign-in-password] [data-testid=login-password]").await
            + page.count("[data-testid=sign-in-password] [data-testid=login-submit]").await
            + page.count("[data-testid=sign-in-password] [data-testid=forgot-link]").await
            + page.count("[data-testid=sign-in-password] [data-testid=remember-me]").await;
        let separators = page.count("[data-testid=login-or]").await;
        let one = want.split(',').count() == 1;
        if drawn != want || form != 4 || (one && separators != 0) {
            return Err(format!("the page drew \"{drawn}\" for the list \"{want}\" ({form} of 4 form parts, {separators} separators)"));
        }
        Ok(format!("the signed-out page drew \"{drawn}\" (the server's list), with the password form, the link to recover it and \"Keep me signed in\""))
    }
    .await;
    page.close().await;
    result
}

/// The account page has the card of the password method, and the gallery has a demo of the view of each method.
async fn signed_in(a: &Admin) -> Result<String, String> {
    a.goto("/admin/account").await?;
    a.wait("[data-testid=account-page] [data-testid=password-card]")
        .await?;
    // One size for every help text of the page: the lines under the card titles and the hints under the fields (issue #341).
    let sizes: Vec<String> = a
        .eval("[...new Set([...document.querySelectorAll('[data-testid=account-page] .card p.dimmed:not(.small), [data-testid=account-page] .description, [data-testid=account-page] [data-testid=password-rule]')].filter(e => e.offsetParent).map(e => getComputedStyle(e).fontSize))]")
        .await?;
    if sizes.len() != 1 {
        return Err(format!("the help texts of the account page come in the sizes {sizes:?}"));
    }
    a.goto("/admin/components").await?;
    a.wait("[data-testid=gallery-signin]").await?;
    let demos: Value = a.eval("[...document.querySelectorAll('[data-testid^=sign-in-demo-]')].map(e => e.dataset.testid)").await?;
    let disabled: bool = a
        .eval("document.querySelector('[data-testid=sign-in-demo-password] [data-testid=login-submit]')?.disabled === true")
        .await?;
    let want = serde_json::json!([
        "sign-in-demo-password",
        "sign-in-demo-google",
        "sign-in-demo-microsoft",
        "sign-in-demo-github",
        "sign-in-demo-oidc"
    ]);
    if demos != want || !disabled {
        return Err(format!(
            "the gallery shows {demos} (the demo does nothing: {disabled})"
        ));
    }
    Ok("the account page has the password card and one size for its help texts, and the gallery shows the view of the password method and of the four providers, which do nothing there".into())
}

async fn run(a: &Admin, base: &str, t: &Target) -> Result<String, String> {
    let out = signed_out(base, t).await?;
    let inside = signed_in(a).await?;
    Ok(format!("{out}; {inside}"))
}

pub(crate) async fn sign_in_methods(a: &Admin, base: &str, t: &Target, r: &mut Report) {
    match run(a, base, t).await {
        Ok(d) => r.record("sign-in-methods", true, d),
        Err(e) => r.record(
            "sign-in-methods",
            false,
            format!("{e} (at {})", a.path().await),
        ),
    }
}
