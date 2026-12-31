//! The first-run setup page on a phone and a tablet. It needs an empty project, so it runs against its own server
//! (its own schema, removed afterwards), like the setup step.

use super::{audit, PHONE, TABLET};
use crate::driver::Admin;
use crate::report::Report;
use crate::runner::serve_local;
use headla::Config;

/// Measure the setup page at one size, with the checklist of password rules showing.
async fn at(base: &str, size: (u32, u32), touch: bool) -> Result<Vec<String>, String> {
    let a = Admin::open_sized(base, size.0, size.1, false).await?;
    let place = format!("setup page at {} px", size.0);
    let result = async {
        a.wait("[data-testid=setup-page]").await?;
        a.type_into("[data-testid=setup-password]", "short").await?;
        a.wait("[data-testid=setup-rules]").await?;
        a.settled().await?;
        let mut found = audit::page(&a, &place, touch).await;
        if touch {
            let axe = a.axe().await?;
            found.extend(axe.iter().map(|v| format!("{place}: {}", v.describe())));
        }
        Ok(found)
    }
    .await;
    a.close().await;
    result
}

/// The setup page at 390 px (measured, with axe) and 768 px.
async fn checked() -> Result<Vec<String>, String> {
    let (started, base) =
        serve_local(Config::for_check(std::process::id(), "phonesetup", false)?).await?;
    let mut found = at(&base, PHONE, true).await;
    if let Ok(more) = at(&base, TABLET, false).await {
        found = found.map(|mut f| {
            f.extend(more);
            f
        });
    }
    started.discard().await;
    found
}

/// The step `phone-setup`.
pub(crate) async fn setup_page(r: &mut Report) {
    match checked().await {
        Ok(found) if found.is_empty() => r.record(
            "phone-setup",
            true,
            "the first-run setup page fits 390 px and 768 px: nothing outside the window, no text cut off, every button, link and field 44 px or more on the phone, axe-core finds 0 violations",
        ),
        Ok(found) => r.record("phone-setup", false, found.join(" | ")),
        Err(e) => r.record("phone-setup", false, e),
    }
}
