//! The row of sections of Settings on a phone (issue #106): the current section is marked, and whole in view, whenever it changes. The page is scrolled
//! to System (the last section, which starts out of view at the end of the row that scrolls sideways): the chip of System becomes the current one and
//! the row scrolls to it, so no chip that is marked is cut off by the edge of the screen.

use crate::driver::Admin;

pub(super) async fn phone(a: &Admin) -> Result<String, String> {
    a.resize(390, 844).await?;
    let seen = async {
        a.goto("/admin/settings").await?;
        a.wait("[data-testid=settings-nav-system]").await?;
        a.eval::<bool>("(document.getElementById('settings-system').scrollIntoView(), true)").await?;
        a.wait_until(
            "the chip of System to be current and whole in view",
            "(() => { const b = document.querySelector('[data-testid=settings-nav-system]'); const r = b.getBoundingClientRect(); return b.getAttribute('aria-current') === 'true' && r.left >= 0 && r.right <= innerWidth; })()",
        )
        .await?;
        a.eval::<String>("[...document.querySelectorAll('[data-testid^=settings-nav-][aria-current=true]')].map(b => b.dataset.testid).join(',')").await
    }
    .await;
    a.resize(1280, 800).await?;
    let seen = seen?;
    if seen != "settings-nav-system" {
        return Err(format!("on a phone the chips marked as current are {seen:?}, not System alone"));
    }
    Ok("on a phone the page scrolled to System makes its chip the current one and the row of chips scrolls so that it is whole in view".into())
}
