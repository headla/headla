//! Review pictures that are measured first: a screen, light, at 1440 px and 390 px, where the step's own measures (`look`, a script
//! that answers a list of faults) and the layout rules (`audit`) must find nothing before its picture is taken. Shared by the steps
//! that take pictures of one screen in a few states (`role_key.rs`, issue #419; `twofactor_kept.rs`, issue #889).

use super::audit;
use crate::driver::Admin;
use std::path::Path;

/// Measure the screen and take its pictures `<dir>/<name>-light-<width>.png`, at 1440 px and 390 px. The window stays at 390 px.
pub(crate) async fn light_shots(a: &Admin, dir: &Path, name: &str, look: &str) -> Result<(), String> {
    light_shots_at(a, dir, name, look, &[(1440, 900), (390, 844)]).await
}

/// [`light_shots`] in windows of these sizes. The window stays at the last one.
pub(crate) async fn light_shots_at(a: &Admin, dir: &Path, name: &str, look: &str, sizes: &[(u32, u32)]) -> Result<(), String> {
    shots_at(a, dir, name, look, sizes, false).await
}

/// [`light_shots_at`] in the dark scheme: the pictures are `<dir>/<name>-dark-<width>.png`, measured the same way. The scheme stays dark.
pub(crate) async fn dark_shots_at(a: &Admin, dir: &Path, name: &str, look: &str, sizes: &[(u32, u32)]) -> Result<(), String> {
    shots_at(a, dir, name, look, sizes, true).await
}

async fn shots_at(a: &Admin, dir: &Path, name: &str, look: &str, sizes: &[(u32, u32)], dark: bool) -> Result<(), String> {
    let scheme = if dark { "dark" } else { "light" };
    a.set_media(dark, true).await?;
    for &(w, h) in sizes {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        a.mouse_away().await?;
        a.settled().await?;
        let mut faults: Vec<String> = a.eval(look).await?;
        faults.extend(a.eval::<Vec<String>>(&audit::script()).await?);
        if !faults.is_empty() {
            return Err(format!("{name} at {w} px: {}", faults.join("; ")));
        }
        a.screenshot(&dir.join(format!("{name}-{scheme}-{w}.png"))).await?;
    }
    Ok(())
}
