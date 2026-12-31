//! `--screenshots DIR`: pictures of every list page, the Columns menu, Activity, the item page,
//! the sign-in page and the first-run setup, in the light and the dark scheme on a desktop (1440 px), a tablet
//! (768 px) and a phone (390 px). One in-process server, one headless browser for each size and scheme, never a visible
//! window. The files are named `<page>-<scheme>-<width>x<height>.png`.

use crate::driver::Admin;
use headla::Config;
use std::path::Path;
use std::time::Duration;

/// The sizes of the pictures: a desktop window, a tablet and a phone.
pub const SIZES: [(u32, u32); 3] = [(1440, 900), (768, 1024), (390, 844)];

/// The signed-in pages: file name, path.
pub const PAGES: [(&str, &str); 15] = [
    ("articles", "/admin/content/articles"),
    ("authors", "/admin/content/authors"),
    ("item", "/admin/content/articles/1"),
    ("activity", "/admin/activity"),
    ("users", "/admin/users"),
    ("roles", "/admin/roles"),
    (
        "role-editor",
        "/admin/roles/018f0000-0000-7000-8000-00000000000e",
    ),
    ("user-new", "/admin/users/new"),
    ("account", "/admin/account"),
    ("item-new", "/admin/content/articles/new"),
    ("tokens", "/admin/tokens"),
    ("jobs", "/admin/jobs"),
    ("model", "/admin/model"),
    ("model-articles", "/admin/model/articles"),
    ("settings", "/admin/settings"),
];

/// Nothing is still loading: no spinner, no skeleton rows.
const SETTLED: &str = "!!document.querySelector('main') && !document.querySelector('.loader:not([data-demo=true])') && !document.querySelector('[data-testid=table-loading]')";

/// The file of a picture: `<page>-<scheme>-<width>x<height>.png`.
pub(crate) fn file(dir: &Path, page: &str, dark: bool, size: (u32, u32)) -> std::path::PathBuf {
    let scheme = if dark { "dark" } else { "light" };
    dir.join(format!("{page}-{scheme}-{}x{}.png", size.0, size.1))
}

/// Open a page, wait until it is drawn, take the picture.
async fn shoot(a: &Admin, path: &str, out: &Path) -> Result<(), String> {
    a.goto(path).await?;
    a.wait("[data-testid=app-header]").await?;
    a.wait_until("the page to settle", SETTLED).await?;
    tokio::time::sleep(Duration::from_millis(500)).await;
    a.screenshot(out).await
}

/// The signed-in pages and the Columns menu in one scheme and size.
async fn signed_in(base: &str, dir: &Path, dark: bool, size: (u32, u32)) -> Result<usize, String> {
    let a = Admin::open_sized(base, size.0, size.1, dark).await?;
    let result = async {
        a.wait("[data-testid=login-card]").await?;
        tokio::time::sleep(Duration::from_millis(600)).await;
        a.screenshot(&file(dir, "login", dark, size)).await?;
        a.sign_in("admin@example.com", crate::password::demo())
            .await?;
        for (name, path) in PAGES {
            shoot(&a, path, &file(dir, name, dark, size)).await?;
        }
        a.goto("/admin/content/articles").await?;
        a.wait_until("the list", SETTLED).await?;
        a.click("[data-testid=columns-menu]").await?;
        a.wait("[data-testid=columns-popover]").await?;
        tokio::time::sleep(Duration::from_millis(400)).await;
        a.screenshot(&file(dir, "columns-menu", dark, size)).await?;
        edited(&a, dir, dark, size).await?;
        Ok(PAGES.len() + 5)
    }
    .await;
    a.close().await;
    result
}

/// Three pictures of a screen in use: a role's Access table, its edit limits in the side panel, and the Settings page with its save bar.
async fn edited(a: &Admin, dir: &Path, dark: bool, size: (u32, u32)) -> Result<(), String> {
    a.goto("/admin/roles/018f0000-0000-7000-8000-00000000000e")
        .await?;
    a.wait("[data-testid=permissions-table]").await?;
    a.wait_until("the table", SETTLED).await?;
    a.eval::<bool>("(document.querySelector('[data-testid=plain-words]').scrollIntoView(), true)")
        .await?;
    tokio::time::sleep(Duration::from_millis(400)).await;
    a.screenshot(&file(dir, "roles-access", dark, size)).await?;
    a.click("[data-testid=grant-articles-update]").await?;
    a.click("[data-testid=level-articles-update-some]").await?;
    a.wait("[data-testid=access-panel]").await?;
    tokio::time::sleep(Duration::from_millis(500)).await;
    a.screenshot(&file(dir, "roles-panel", dark, size)).await?;
    a.goto("/admin/settings").await?;
    a.wait_until(
        "the settings",
        "!!document.querySelector('[data-testid=project-input]')",
    )
    .await?;
    a.set_value("[data-testid=project-input]", "Headla Demo shop")
        .await?;
    a.wait("[data-testid=save-bar]").await?;
    tokio::time::sleep(Duration::from_millis(400)).await;
    a.screenshot(&file(dir, "settings-save-bar", dark, size))
        .await
}

/// A browser of this size and scheme, signed in as the administrator; it is closed again when the sign-in fails.
pub(crate) async fn signed_in_browser(
    base: &str,
    size: (u32, u32),
    dark: bool,
) -> Result<Admin, String> {
    let a = Admin::open_sized(base, size.0, size.1, dark).await?;
    let signed = async {
        a.wait("[data-testid=login-card]").await?;
        a.sign_in("admin@example.com", crate::password::demo())
            .await
    }
    .await;
    match signed {
        Ok(()) => Ok(a),
        Err(e) => {
            a.close().await;
            Err(e)
        }
    }
}

/// The first-run setup page of an empty project.
async fn setup(base: &str, dir: &Path, dark: bool, size: (u32, u32)) -> Result<usize, String> {
    let a = Admin::open_sized(base, size.0, size.1, dark).await?;
    let result = async {
        a.wait("[data-testid=setup-page]").await?;
        tokio::time::sleep(Duration::from_millis(600)).await;
        a.screenshot(&file(dir, "setup", dark, size)).await?;
        Ok(1)
    }
    .await;
    a.close().await;
    result
}

/// The ids of the cards of the components gallery, in page order, read from the page itself, so a new card is pictured without
/// a list to keep up to date.
const SECTIONS: &str = "[...document.querySelectorAll('section.gallery-section')].map(s => s.dataset.testid.replace(/^gallery-/, ''))";

/// The sections the gallery listed; none is a failure, never a run without section pictures (issue #498).
fn listed(sections: Vec<String>) -> Result<Vec<String>, String> {
    if sections.is_empty() {
        return Err("the components gallery lists no section to picture".into());
    }
    Ok(sections)
}

/// The gallery in one scheme and size: each section, and each popover open.
async fn gallery_pictures(
    base: &str,
    dir: &Path,
    dark: bool,
    size: (u32, u32),
) -> Result<usize, String> {
    let a = signed_in_browser(base, size, dark).await?;
    let result = async {
        a.goto("/admin/components").await?;
        a.wait("[data-testid=gallery]").await?;
        a.wait_until("the page to settle", SETTLED).await?;
        a.screenshot(&file(dir, "gallery", dark, size)).await?;
        let sections = listed(a.eval(SECTIONS).await?)?;
        for id in &sections {
            let at = format!("[data-testid=gallery-{id}]");
            a.eval::<bool>(&format!(
                "(document.querySelector({at:?}).scrollIntoView({{ block: 'start' }}), true)"
            ))
            .await?;
            tokio::time::sleep(Duration::from_millis(250)).await;
            a.screenshot(&file(dir, &format!("gallery-{id}"), dark, size))
                .await?;
        }
        for (n, (open, shown, _)) in crate::steps::ui::gallery::GALLERY.iter().enumerate() {
            match open.strip_prefix("type:") {
                Some(field) => a.set_value(field, "a").await?,
                None => a.click(open).await?,
            }
            a.wait(shown).await?;
            tokio::time::sleep(Duration::from_millis(350)).await;
            a.screenshot(&file(dir, &format!("popover-{n}"), dark, size))
                .await?;
            a.goto("/admin/components").await?;
            a.wait("[data-testid=gallery]").await?;
        }
        Ok(1 + sections.len() + crate::steps::ui::gallery::GALLERY.len())
    }
    .await;
    a.close().await;
    result
}

/// Every picture of the gallery: closed, by section, and with each popover open.
pub async fn take_gallery(base: &str, dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut taken = 0;
    for size in SIZES {
        for dark in [false, true] {
            taken += gallery_pictures(base, dir, dark, size).await?;
        }
    }
    Ok(taken)
}

/// Every picture; the number taken, or the first thing that went wrong.
pub async fn take_all(base: &str, dir: &Path) -> Result<usize, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let cfg = Config::for_check(std::process::id(), "empty", false)?;
    let (empty, empty_base) = crate::runner::serve_local(cfg).await?;
    let mut taken = 0;
    for size in SIZES {
        for dark in [false, true] {
            taken += signed_in(base, dir, dark, size).await?;
            taken += setup(&empty_base, dir, dark, size).await?;
        }
    }
    empty.discard().await;
    Ok(taken)
}

#[cfg(test)]
#[path = "batch_tests.rs"]
mod tests;
