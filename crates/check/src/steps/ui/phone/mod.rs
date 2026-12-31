//! The admin on a phone (390 px) and a tablet (768 px), issue #195. Every screen is opened in a window of that
//! width and measured (`audit`): no sideways scroll except a table's own area, nothing outside the window, no text
//! cut off, and on a phone every button, link and field is at least 44 px. At 390 px axe-core runs on each screen
//! too, the sidebar is a menu button (it opens, closes with a tap outside, with Escape and when a link is followed),
//! and the panels opened from a screen (the right panel, the Columns menu, a dialog) fit the window.

mod audit;
mod menu;
mod setup;

pub(crate) use setup::setup_page;

use crate::driver::Admin;
use crate::report::Report;
use crate::steps::ui::axe_pages::note;
use crate::steps::ui::a11y::{open_signed_out, open_still as open, PAGES, SIGNED_OUT};

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[
    crate::steps::StepInfo::new("phone", 270),
    crate::steps::StepInfo::local("phone-setup", 575),
];

/// A phone and a tablet, as the pictures of `--screenshots` have them.
pub const PHONE: (u32, u32) = (390, 844);
pub const TABLET: (u32, u32) = (768, 1024);

/// The sign-in and recovery pages, before signing in: measured, then axe.
async fn signed_out(a: &Admin, touch: bool, found: &mut Vec<String>) {
    for page in SIGNED_OUT {
        let path = page.0;
        let seen = async {
            open_signed_out(a, page).await?;
            Ok::<_, String>(audit::page(a, &format!("{path} (signed out)"), touch).await)
        }
        .await;
        match seen {
            Ok(list) => found.extend(list),
            Err(e) => found.push(format!("{path}: {e}")),
        }
        if touch {
            note(found, path, a.axe().await);
        }
    }
}

/// Every signed-in screen at the width of `a`: measured, and with axe-core when `touch` (a phone).
async fn screens(a: &Admin, touch: bool, found: &mut Vec<String>) {
    let width = if touch { PHONE.0 } else { TABLET.0 };
    for path in PAGES {
        match open(a, path).await {
            Ok(()) => {
                found.extend(audit::page(a, &format!("{path} at {width} px"), touch).await);
                if touch {
                    note(found, path, a.axe().await);
                }
            }
            Err(e) => found.push(format!("{path}: {e}")),
        }
    }
}

/// The whole phone sweep at 390 px with the text size `size` (issue #269), the window `a` signed in already at that size: the sign-in and
/// recovery pages in a window of their own (they have no account, so the size comes from the copy the browser keeps, as after a sign-out),
/// then every screen, the menu and the panels. The problems found.
pub(crate) async fn phone_at_size(a: &Admin, base: &str, size: &str) -> Vec<String> {
    let mut found = vec![];
    match Admin::open_sized(base, PHONE.0, PHONE.1, false).await {
        Ok(visitor) => {
            let kept = format!("localStorage.setItem('headla.reading', JSON.stringify({{ text_size: '{size}', font: 'default' }}))");
            match visitor.page.evaluate_on_new_document(kept).await {
                Ok(_) => signed_out(&visitor, true, &mut found).await,
                Err(e) => found.push(format!("the visitor window: {e}")),
            }
            visitor.close().await;
        }
        Err(e) => found.push(format!("the visitor window: {e}")),
    }
    screens(a, true, &mut found).await;
    menu::menu_and_panels(a, &mut found).await;
    found
}

/// Every screen at 390 px with the account's text size set to `size` first: the whole phone sweep, at that size. Whatever happens, the
/// account reads the default size again before this returns, so no later run or step starts at a size nobody chose.
async fn at_size(base: &str, size: &str) -> Result<(usize, Vec<String>), String> {
    let a = Admin::open_sized(base, PHONE.0, PHONE.1, false).await?;
    let done = chosen_sweep(&a, base, size).await;
    let back = async {
        a.goto("/admin/account").await?;
        a.click("[data-testid=text-size-choice-default]").await?;
        a.wait_until("the default size", "document.documentElement.getAttribute('data-text-size') === 'default'").await
    }
    .await;
    a.close().await;
    match (done, back) {
        (Ok(d), Ok(())) => Ok(d),
        (Ok(_), Err(e)) => Err(format!("the default size could not be chosen again: {e}")),
        (Err(e), Ok(())) => Err(e),
        (Err(e), Err(b)) => Err(format!("{e}; and the default size could not be chosen again: {b}")),
    }
}

async fn chosen_sweep(a: &Admin, base: &str, size: &str) -> Result<(usize, Vec<String>), String> {
    a.goto("/admin/").await?;
    a.sign_in("admin@example.com", crate::password::demo()).await?;
    a.goto("/admin/account").await?;
    a.click(&format!("[data-testid=text-size-choice-{size}]")).await?;
    a.wait_until("the size", &format!("document.documentElement.getAttribute('data-text-size') === '{size}'")).await?;
    a.settled().await?;
    let found = phone_at_size(a, base, size).await;
    Ok((PAGES.len() + SIGNED_OUT.len() + 5, found))
}

/// Every screen at 390 px, then the menu and the panels, then every screen again at 768 px.
/// The number of screens measured and the problems found.
pub(crate) async fn sweep(base: &str) -> Result<(usize, Vec<String>), String> {
    sweep_at(base, None).await
}

/// The same sweep with the text size `size` chosen on the account page first (`headla-check --phone` with `HEADLA_CHECK_TEXT_SIZE`, issue #269).
async fn sweep_at(base: &str, size: Option<&str>) -> Result<(usize, Vec<String>), String> {
    if let Some(size) = size {
        return at_size(base, size).await;
    }
    let a = Admin::open_sized(base, PHONE.0, PHONE.1, false).await?;
    let mut found = vec![];
    signed_out(&a, true, &mut found).await;
    a.resize(TABLET.0, TABLET.1).await?;
    signed_out(&a, false, &mut found).await;
    a.resize(PHONE.0, PHONE.1).await?;
    a.goto("/admin/").await?;
    a.sign_in("admin@example.com", crate::password::demo())
        .await?;
    screens(&a, true, &mut found).await;
    menu::menu_and_panels(&a, &mut found).await;
    a.resize(TABLET.0, TABLET.1).await?;
    screens(&a, false, &mut found).await;
    a.close().await;
    Ok((2 * (PAGES.len() + SIGNED_OUT.len()) + 5, found))
}

/// Record the step.
pub(crate) fn record(
    r: &mut Report,
    done: (Result<(usize, Vec<String>), String>, std::time::Duration),
) {
    let (result, took) = done;
    match result {
        Ok((n, found)) if found.is_empty() => r.record_timed(
            "phone",
            true,
            format!("{n} screens and panels measured at 390 px and 768 px: no sideways scroll but a table's own, nothing outside the window, no text cut off; at 390 px every button, link, slider and field is 44 px or more, every field has text of 16 px or more (iOS Safari does not zoom), a dialog fits the window with its footer in view, axe-core finds 0 violations, the sidebar is a menu button that opens, and closes with a tap outside, Escape or a followed link"),
            took,
        ),
        Ok((_, found)) => r.record_timed("phone", false, format!("{} problems: {}", found.len(), found.join(" | ")), took),
        Err(e) => r.record_timed("phone", false, e, took),
    }
}

/// `headla-check --phone`: print what is wrong on each screen, for whoever fixes it.
pub async fn print(base: &str) -> i32 {
    let size = crate::env::get("HEADLA_CHECK_TEXT_SIZE").ok();
    match sweep_at(base, size.as_deref()).await {
        Ok((n, found)) => {
            println!("{n} screens and panels measured, {} problems", found.len());
            found.iter().for_each(|p| println!("  {p}"));
            i32::from(!found.is_empty())
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}
