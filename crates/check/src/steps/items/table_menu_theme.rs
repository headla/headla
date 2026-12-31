//! The Columns menu in the light and the dark theme, on the list of articles and on the fields page (issue #489): the same look rules
//! (`table_look::MENU_LOOK_FAULTS`) on a table with no unnamed column and on one with an actions column, with a picture of each.
//! Part of the `table` step (`table_resize::pictures`).

use super::datatable::{close_menu, open_menu};
use super::table_look::MENU_LOOK_FAULTS;
use crate::driver::steady::STEADY_LIMIT;
use crate::driver::Admin;

/// The themes the pictures are taken in, as the root's `data-theme` names them.
pub(super) const THEMES: [&str; 2] = ["light", "dark"];

/// Set the theme on the root; the caller puts the old one back with `restore_theme`.
pub(super) async fn set_theme(a: &Admin, theme: &str) -> Result<(), String> {
    a.eval::<bool>(&format!("(document.documentElement.dataset.theme = {theme:?}, true)")).await?;
    a.settled().await
}

/// The theme the page had before, or none.
pub(super) async fn theme_now(a: &Admin) -> Result<String, String> {
    a.eval("document.documentElement.getAttribute('data-theme') || ''").await
}

pub(super) async fn restore_theme(a: &Admin, before: &str) -> Result<(), String> {
    a.eval::<bool>(&format!(
        "((b) => {{ if (b) {{ document.documentElement.setAttribute('data-theme', b); }} else {{ document.documentElement.removeAttribute('data-theme'); }} return true; }})({before:?})"
    ))
    .await?;
    Ok(())
}

/// The open menu of the list of articles in each theme at each width, with the look rules of #489.
pub(super) async fn menu_themes(a: &Admin) -> Result<(), String> {
    menu_in_themes(a, "item-row", "articles", "the Columns menu").await
}

/// The menu of the page showing `ready`, in each theme at each width: a picture named `<name>-columns-menu-<theme>-<width>` and the look rules.
async fn menu_in_themes(a: &Admin, ready: &str, name: &str, what: &str) -> Result<(), String> {
    for theme in THEMES {
        set_theme(a, theme).await?;
        for (width, height) in [(1440, 900), (390, 844)] {
            a.resize(width, height).await?;
            a.wait(&format!("[data-testid={ready}]")).await?;
            a.settled().await?;
            open_menu(a).await?;
            a.settled().await?;
            a.screenshot(std::path::Path::new(&format!("shots/review-489/{name}-columns-menu-{theme}-{width}.png"))).await?;
            let faults = a.read_steady(MENU_LOOK_FAULTS, STEADY_LIMIT).await;
            close_menu(a).await?;
            let faults = faults?;
            if !faults.is_empty() {
                return Err(format!("{what} at {width} px in the {theme} theme: {faults}"));
            }
        }
    }
    Ok(())
}

/// The fields page of articles: its Columns menu, where the actions column has no name, at both widths and in both themes.
pub(super) async fn fields_pictures(a: &Admin) -> Result<(), String> {
    a.goto("/admin/model/articles").await?;
    a.wait("[data-testid=field-edit-title]").await?;
    let before = theme_now(a).await?;
    let done = fields_in_themes(a).await;
    let back = restore_theme(a, &before).await;
    done.and(back)
}

async fn fields_in_themes(a: &Admin) -> Result<(), String> {
    menu_in_themes(a, "field-edit-title", "fields", "the Columns menu of the fields page").await
}
