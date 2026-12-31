//! Issue #1515: what a camera wrote beside a photo. An administrator turns "Keep the camera data of photos" on in Settings with the keyboard and saves:
//! a photo that is uploaded then comes back as it was sent. With the setting off again, the same photo comes back without its place, time and
//! device, with its picture data untouched, and the browser still draws it upright. The closest steps, `files-formats` (`formats.rs`) and
//! `settings-page` (`settings/page.rs`), ask the API only, and are at the size limit of a file.

use super::api::{get, upload};
use super::library::shot;
use crate::clean;
use crate::driver::Admin;
use crate::steps::settings::kept;
use crate::target::Target;
use headla_testkit::pictures::geotagged;

crate::steps::auto_step!("camera-data", 398, |c, r| {
    if let Some(admin) = c.admin {
        let fails = clean::as_admin(c.target, NAMES, async |token| {
            kept::kept_page(c.target, admin, run(admin, c.target, token)).await
        })
        .await;
        r.record_fails("camera-data", &fails, "with \"Keep the camera data of photos\" turned on by keyboard in Settings a photo came back as it was sent; with it off the same photo came back without its place, time and device, with the same picture data, and the browser drew it upright; on a phone the setting is 44 px high and fits the screen");
    }
});

const NAMES: clean::Names<'static> = clean::Names {
    files: &["selftest-camera-kept.jpg", "selftest-camera-gone.jpg"],
    ..clean::Names::NONE
};

const INPUT: &str = "camera-data-input";

/// Turn the setting on or off with the keyboard and save it.
async fn choose(a: &Admin, on: bool) -> Result<(), String> {
    let is = |on: bool| {
        format!("document.querySelector('[data-testid={INPUT}]')?.getAttribute('aria-checked') === '{on}'")
    };
    a.wait_until("the setting to be the other way", &is(!on)).await?;
    a.eval::<bool>("(document.querySelector('#settings-files-title').focus(), true)")
        .await?;
    a.tab_to(INPUT, 4).await?;
    a.press("Space").await?;
    a.wait_until("the setting to change", &is(on)).await?;
    a.tab_to("project-save", 30).await?;
    a.press("Enter").await?;
    a.wait_until(
        "the saved setting",
        &format!("!document.querySelector('[data-testid=save-bar]') && {}", is(on)),
    )
    .await
}

/// The photo uploaded as `name`, as it comes back.
async fn sent_back(t: &Target, token: &str, name: &str) -> Result<Vec<u8>, String> {
    let up = upload(t, Some(token), name, &geotagged::jpeg().sent).await;
    let id = up.data()["id"].as_i64();
    let id = id.ok_or_else(|| format!("the upload of {name} answered {}", up.text))?;
    Ok(get(t, Some(token), &format!("/assets/{id}")).await.bytes)
}

/// The size the browser draws a JPEG at: it turns the picture as its data say.
async fn drawn(a: &Admin, jpeg: &[u8]) -> Result<Vec<u32>, String> {
    a.eval(&format!(
        "(async () => {{ const i = new Image(); i.src = URL.createObjectURL(new Blob([new Uint8Array({jpeg:?})], {{ type: 'image/jpeg' }})); await i.decode(); return [i.naturalWidth, i.naturalHeight]; }})()"
    ))
    .await
}

/// The setting at this size: the touch target is high enough on a phone, and no text is wider than the screen.
async fn fits(a: &Admin, size: (u32, u32)) -> Result<(), String> {
    a.resize(size.0, size.1).await?;
    a.eval::<bool>("(document.querySelector('#settings-files').scrollIntoView({ block: 'center' }), true)")
        .await?;
    a.settled().await?;
    let sound: bool = a
        .eval(&format!("(() => {{ const l = document.querySelector('[data-testid={INPUT}]').getBoundingClientRect(), c = document.querySelector('[data-testid=files-card]'); return (innerWidth > 390 || l.height >= 44) && c.scrollWidth <= c.clientWidth && c.getBoundingClientRect().right <= innerWidth; }})()"))
        .await?;
    shot(a, &format!("settings-files-{}", size.0)).await?;
    if sound {
        Ok(())
    } else {
        Err(format!("at {} px the setting is too low or cut off", size.0))
    }
}

async fn run(a: &Admin, t: &Target, token: &str) -> Result<(), String> {
    a.goto("/admin/settings").await?;
    a.wait("[data-testid=files-card]").await?;
    choose(a, true).await?;
    let photo = geotagged::jpeg();
    if sent_back(t, token, NAMES.files[0]).await? != photo.sent {
        return Err("with the setting on the photo did not come back as it was sent".into());
    }
    choose(a, false).await?;
    let gone = sent_back(t, token, NAMES.files[1]).await?;
    if gone != photo.kept {
        return Err("with the setting off the photo did not come back without its camera data".into());
    }
    let size = drawn(a, &gone).await?;
    if size != [64, 40] {
        return Err(format!("the browser draws the photo at {size:?}, not upright at 64 by 40"));
    }
    let seen = async {
        fits(a, (1440, 900)).await?;
        fits(a, (390, 844)).await
    }
    .await;
    a.resize(1280, 800).await?;
    seen
}
