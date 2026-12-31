//! Issue #1501: the secret of an emailed link stands after the `#`, where a browser sends it to no server, and leaves the address bar once
//! the page has read it. The steps `invite`, `reset` and `email` open their links here, so each of the three is held to it.

use crate::driver::Admin;

/// The address (`/admin/<page>#token=…`) of the link in a message.
pub(crate) fn link_in(mail: &str, page: &str) -> Result<String, String> {
    let start = mail
        .find(&format!("/admin/{page}#token="))
        .ok_or_else(|| format!("the message has no link to {page} with its secret after the #: {mail}"))?;
    Ok(mail[start..].chars().take_while(|c| !c.is_whitespace()).collect())
}

/// Open the link `link` of an email to `page`: the page is there, and neither the address bar nor the history entry holds the secret.
pub(crate) async fn open(a: &Admin, link: &str, page: &str) -> Result<(), String> {
    let secret = link.split("token=").nth(1).unwrap_or_default();
    if a.path().await == format!("/admin/{page}") {
        // The page is there already: only the fragment is new, so the browser loads nothing (and the driver would wait for a load).
        a.eval::<bool>(&format!("(location.assign({link:?}), true)")).await?;
    } else {
        a.goto(link).await?;
    }
    a.wait(&format!("[data-testid={page}-page]")).await?;
    a.wait_until("the secret to leave the address bar", "!location.hash && !location.search").await?;
    // The form of the new link is drawn in the frame after.
    a.frames(2).await?;
    let address: String = a.eval("location.href").await?;
    if secret.is_empty() || address.contains(secret) || !address.ends_with(&format!("/admin/{page}")) {
        return Err(format!("the address of the opened link is {address}"));
    }
    Ok(())
}

/// Load the page of an opened link again: it has forgotten the secret and says at once that the link has to be opened again.
pub(crate) async fn loaded_again(a: &Admin, page: &str) -> Result<(), String> {
    // Another page first: opening the same address again would not say whether the page was loaded.
    a.goto("/admin/forgot-password").await?;
    a.wait("[data-testid=forgot-page]").await?;
    a.goto(&format!("/admin/{page}")).await?;
    let error = format!("[data-testid={page}-error]");
    a.wait(&error).await?;
    let said = a.text(&error).await?;
    if !said.contains("Open the link in your email again") {
        return Err(format!("the page without its secret says \"{said}\""));
    }
    a.click(&format!("[data-testid={page}-submit]")).await?;
    let still = a.text(&error).await?;
    if still != said {
        return Err(format!("the button without a secret says \"{still}\""));
    }
    pictures(a, page).await
}

/// The page without its secret, light, at 390 and 1440 px, when the run names a folder for pictures (`HEADLA_CHECK_SHOTS`).
async fn pictures(a: &Admin, page: &str) -> Result<(), String> {
    for (width, height) in [(390, 844), (1440, 900)] {
        if let Some(file) = crate::env::review_shot(&format!("{page}-open-again-light-{width}")) {
            a.resize(width, height).await?;
            a.screenshot(&file).await?;
            a.resize(1280, 800).await?;
        }
    }
    Ok(())
}
