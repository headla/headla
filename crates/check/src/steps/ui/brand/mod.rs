//! The final brand (issue #209): the pulsar mark everywhere the old one was, the navy and cornflower themes with no teal, the
//! space panel of the sign-in page, and motion that is small and stops under `prefers-reduced-motion`. A browser of its own
//! looks at the sign-in page and at a signed-in page in the light and the dark theme; the contrast of the tokens is held
//! by the unit tests of the admin, axe-core by the sweeps, and the focus by the keyboard step, in both themes.

mod probe;

use crate::driver::Admin;
use crate::report::Report;
use probe::{MARK_DARK, MARK_LIGHT};

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("brand", 280)];

const GLOW: &str = "[data-testid=login-art-logo]";
const LOADER: &str = "[data-testid=loader-demo]";

/// The mark a theme draws.
fn file(dark: bool) -> &'static str {
    if dark {
        MARK_DARK
    } else {
        MARK_LIGHT
    }
}

/// The sign-in page in one theme: tokens, marks, panel, and its glow, which stops under reduced motion.
async fn sign_in_page(a: &Admin, dark: bool) -> Result<(), String> {
    a.set_media(dark, false).await?;
    a.goto("/admin/").await?;
    a.wait("[data-testid=login-card]").await?;
    a.settled().await?;
    probe::tokens(a, dark).await?;
    probe::mark(a, "[data-testid=brand-mark]", file(dark)).await?;
    if a.count("[data-testid=login-form-panel] .brand-mark").await != 1 {
        return Err("the form of the sign-in page draws the logo more than once (issue #342)".into());
    }
    probe::mark(a, GLOW, MARK_DARK).await?;
    if probe::running(a, GLOW).await? != 1 {
        return Err("the logo of the sign-in panel does not glow".into());
    }
    a.set_media(dark, true).await?;
    a.wait_until(
        "the glow to stop under reduced motion",
        &format!("getComputedStyle(document.querySelector('{GLOW}')).animationName === 'none'"),
    )
    .await?;
    if probe::running(a, GLOW).await? != 0 {
        return Err("the glow runs under reduced motion".into());
    }
    a.set_media(dark, false).await
}

/// The loading indicator on the components page: the beams pulse and the ring turns, and both stop under reduced motion.
async fn loader(a: &Admin, dark: bool) -> Result<(), String> {
    a.goto("/admin/components").await?;
    a.wait(LOADER).await?;
    let ring = if dark {
        "rgb(90, 155, 252)"
    } else {
        "rgb(47, 111, 224)"
    };
    let fill: String = a
        .eval(&format!(
            "getComputedStyle(document.querySelector('{LOADER} .loader-ring')).fill"
        ))
        .await?;
    if fill != ring {
        return Err(format!("the ring of the loader is {fill}, not {ring}"));
    }
    if probe::running(a, LOADER).await? != 2 {
        return Err("the loader does not pulse its beams and turn its ring".into());
    }
    a.set_media(dark, true).await?;
    a.wait_until(
        "the loader to stop under reduced motion",
        &format!("getComputedStyle(document.querySelector('{LOADER} .loader-ring')).animationName === 'none'"),
    )
    .await?;
    if probe::running(a, LOADER).await? != 0 {
        return Err("the loader moves under reduced motion".into());
    }
    a.set_media(dark, false).await
}

/// A signed-in page in one theme: the header mark, the tokens and the loader.
async fn signed_in(a: &Admin, dark: bool) -> Result<(), String> {
    a.set_media(dark, false).await?;
    a.goto("/admin/content/articles").await?;
    a.wait("[data-testid=app-header]").await?;
    a.settled().await?;
    probe::tokens(a, dark).await?;
    probe::mark(
        a,
        "[data-testid=app-header] [data-testid=brand-mark]",
        file(dark),
    )
    .await?;
    loader(a, dark).await
}

async fn run(base: &str) -> Result<String, String> {
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    let result = async {
        probe::favicons(&a).await?;
        probe::no_teal_and_a_boot_loader(&a).await?;
        sign_in_page(&a, false).await?;
        sign_in_page(&a, true).await?;
        a.set_media(false, false).await?;
        a.sign_in("admin@example.com", crate::password::demo()).await?;
        signed_in(&a, false).await?;
        signed_in(&a, true).await?;
        Ok("the pulsar mark is on the sign-in page (once) and in the header, the colour-on-light drawing in the light theme and the colour-on-dark one in the dark theme (both files load); two favicons, one for light tabs and one for dark; the tokens are the navy and cornflower brand in both themes and the stylesheet has no teal; the page before the admin loads draws the mark; the sign-in panel is navy with a logo that glows, the loader's beams pulse and its ring turns, and all of it stops under prefers-reduced-motion".to_string())
    }
    .await;
    a.close().await;
    result
}

/// The step: its own browser, so it can run beside the others.
pub(crate) async fn brand(base: &str, r: &mut Report) {
    match tokio::time::timeout(std::time::Duration::from_secs(150), run(base)).await {
        Ok(Ok(d)) => r.record("brand", true, d),
        Ok(Err(e)) => r.record("brand", false, e),
        Err(_) => r.record("brand", false, "did not finish in 150 s"),
    }
}
