//! The pictures of issue #544, taken by the step `role-areas` when the run names a folder for them (`HEADLA_CHECK_SHOTS`): the navigation
//! of the admin, the editor and the author (the sidebar at 1440 px, the opened menu at 390 px), the admin's Settings hub and the editor's
//! no-access screen, in the light and the dark theme at 1440 and 390 px.

use crate::driver::Admin;

/// The widths and heights of the pictures.
const SIZES: [(u32, u32); 2] = [(1440, 900), (390, 844)];

/// A page to take: (name of the picture, address, what has to be drawn first).
type Page = (&'static str, &'static str, &'static str);

/// Each role, and the pages of it to take.
const PAGES: [(&str, &[Page]); 3] = [
    (
        "admin",
        &[
            ("nav", "/admin/content/articles", "[data-testid=item-row]"),
            ("hub", "/admin/model", "[data-testid=hub-nav]"),
        ],
    ),
    (
        "editor",
        &[
            ("nav", "/admin/content/articles", "[data-testid=item-row]"),
            ("no-access", "/admin/model", "[data-testid=no-access]"),
        ],
    ),
    (
        "author",
        &[("nav", "/admin/content/articles", "[data-testid=item-row]")],
    ),
];

/// Take every picture, when the run asks for them.
pub(super) async fn take(base: &str) -> Result<(), String> {
    if crate::env::review_shot("probe").is_none() {
        return Ok(());
    }
    for (role, pages) in PAGES {
        let a = super::role_areas::sign_in(base, role).await?;
        let result = role_pictures(&a, role, pages).await;
        a.close().await;
        result?;
    }
    Ok(())
}

async fn role_pictures(a: &Admin, role: &str, pages: &[Page]) -> Result<(), String> {
    for dark in [false, true] {
        a.set_media(dark, true).await?;
        for page in pages {
            for size in SIZES {
                picture(a, (role, dark), page, size).await?;
            }
        }
    }
    Ok(())
}

/// One picture: the page at a size, settled; on a phone the navigation is taken with its menu open, and the no-access screen's way back
/// is measured first.
async fn picture(a: &Admin, (role, dark): (&str, bool), (name, path, ready): &Page, (w, h): (u32, u32)) -> Result<(), String> {
    a.resize(w, h).await?;
    a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
    a.goto(path).await?;
    a.wait(ready).await?;
    if *name == "no-access" {
        super::role_areas_look::way_back(a, w).await?;
        super::role_areas_look::no_access(a, &format!("{role} at {w}px")).await?;
    }
    if *name == "nav" && w < 900 {
        // The entries are in the page also while the menu is shut: wait for its scrim, which is drawn only while it is open.
        a.open_menu("[data-testid=toggle-nav]", "[data-testid=nav-scrim]").await?;
        super::role_areas_look::drawer_edge(a, &format!("{role} at {w}px")).await?;
    }
    // The menu's toggle was clicked for the phone picture before: no picture keeps its hover tint (review of #544).
    a.mouse_away().await?;
    a.settled().await?;
    // The hub's list of collections holds the Files, whose long note the reader's list has not: measured as the reader's is (#546 review).
    if *name == "hub" {
        super::role_settings_look::check(a, "model", w).await?;
    }
    let theme = if dark { "dark" } else { "light" };
    if let Some(file) = crate::env::review_shot(&format!("{role}-{name}-{theme}-{w}")) {
        a.screenshot(&file).await?;
    }
    Ok(())
}
