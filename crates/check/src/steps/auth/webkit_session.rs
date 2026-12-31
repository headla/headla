//! Issue #390: the session of the web admin in WebKit at a plain `http://127.0.0.1` address. WebKit keeps no `Secure` cookie from
//! plain http, so there the refresh cookie has no `Secure` flag (issue #263); this step signs in with WebKit, checks the cookie it
//! holds (HttpOnly, not Secure, SameSite=Strict, path /), reloads the page and stays signed in through that cookie, and signs out.
//! The same checks in Chromium are the `cookie` step (cookie.rs), which cannot show what WebKit stores.
//!
//! It needs the server in the process (its address is plain http on 127.0.0.1) and runs after the Chromium of the main run has
//! closed, so the two browsers never run at once.

use crate::webkit::WebKit;
use serde_json::Value;

crate::steps::auto_step!(local "webkit-session", 530, |c, r| {
    let checked = match WebKit::open(c.base).await {
        Ok(w) => {
            let done = signed_in_across_reload(&w).await;
            w.close().await;
            done
        }
        Err(e) => Err(e),
    };
    match checked {
        Ok(d) => r.record("webkit-session", true, d),
        Err(e) => r.record("webkit-session", false, e),
    }
});

/// The name the refresh cookie has at an address of this protocol (see `cookie_name` of cookie.rs).
fn cookie_name(https: bool) -> &'static str {
    if https {
        "__Host-headla_refresh"
    } else {
        "headla_refresh"
    }
}

/// Is the refresh cookie among `cookies` (as WebDriver gives them) HttpOnly, SameSite=Strict on path `/`, and `Secure` exactly
/// when the address is `https`? A sentence that says so, or the fault.
fn verdict(cookies: &[Value], https: bool) -> Result<String, String> {
    let name = cookie_name(https);
    let c = cookies
        .iter()
        .find(|c| c["name"] == name)
        .ok_or_else(|| format!("no {name} cookie in WebKit after sign-in"))?;
    let flag = |key: &str| c[key].as_bool().unwrap_or(false);
    let same_site = c["sameSite"].as_str().unwrap_or("none given");
    let path = c["path"].as_str().unwrap_or("");
    if !(flag("httpOnly") && flag("secure") == https && same_site == "Strict" && path == "/") {
        return Err(format!(
            "the {name} cookie in WebKit: HttpOnly {}, Secure {} (expected {https}), SameSite {same_site}, path {path}",
            flag("httpOnly"),
            flag("secure")
        ));
    }
    Ok(format!(
        "the cookie {name} (HttpOnly, Secure {https}, SameSite=Strict, path /)"
    ))
}

/// Sign in, check the cookie, reload and stay signed in, sign out.
async fn signed_in_across_reload(w: &WebKit) -> Result<String, String> {
    w.goto("/admin/").await?;
    w.type_into("[data-testid=login-email]", "admin@example.com")
        .await?;
    w.type_into("[data-testid=login-password]", crate::password::demo())
        .await?;
    w.click("[data-testid=login-submit]").await?;
    w.wait("[data-testid=app-header]")
        .await
        .map_err(|e| format!("sign-in in WebKit: {e}"))?;
    let https = w.eval("location.protocol").await? == "https:";
    let cookie = verdict(&w.cookies().await?, https)?;
    let readable = w.eval("document.cookie").await?;
    if readable.as_str().is_some_and(|c| c.contains("headla")) {
        return Err(format!("a script in WebKit can read the cookie: {readable}"));
    }
    w.reload().await?;
    w.wait("[data-testid=app-header]")
        .await
        .map_err(|e| format!("signed out by a reload in WebKit: {e}"))?;
    verdict(&w.cookies().await?, https).map_err(|e| format!("after the reload: {e}"))?;
    w.click("[data-testid=sign-out]").await?;
    w.wait("[data-testid=login-card]").await?;
    let name = cookie_name(https);
    if w.cookies().await?.iter().any(|c| c["name"] == name) {
        return Err(format!("the {name} cookie is still in WebKit after Sign out"));
    }
    Ok(format!(
        "WebKit signed in at a plain http address and holds {cookie}; a reload stayed signed in through it, and Sign out removed it"
    ))
}

#[cfg(test)]
#[path = "webkit_session_tests.rs"]
mod tests;
