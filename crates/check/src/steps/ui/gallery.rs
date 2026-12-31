//! The popovers of the components gallery (issue #103), and its menu, tooltip, dialog and sheet (issue #406): the self-test opens each one in turn,
//! runs axe-core on the page with it open and closes it. The same list drives the screenshots.

use super::a11y::SETTLED;
use super::axe_pages::look_at;
use crate::driver::Admin;

/// The popovers of the components gallery: what opens each and what it shows. An open selector
/// that starts with `type:` is a field the popover opens from by typing into it.
pub(crate) const GALLERY: [(&str, &str, &str); 14] = [
    (
        "[data-testid=g-select]",
        "[data-testid=g-select-popover]",
        "the Select list",
    ),
    (
        "[data-testid=g-select-rich]",
        "[data-testid=g-select-rich-popover]",
        "the Select list with groups and icons",
    ),
    (
        "[data-testid=g-select-long]",
        "[data-testid=g-select-long-popover]",
        "the searchable Select list",
    ),
    (
        "[data-testid=g-multi-open]",
        "[data-testid=g-multi-popover]",
        "the MultiSelect list",
    ),
    (
        "type:[data-testid=g-auto]",
        "[data-testid=g-auto-popover]",
        "the Autocomplete suggestions",
    ),
    (
        "[data-testid=g-date-open]",
        "[data-testid=g-date-calendar]",
        "the date calendar",
    ),
    (
        "[data-testid=g-datetime-date-open]",
        "[data-testid=g-datetime-date-calendar]",
        "the date and time calendar",
    ),
    (
        "[data-testid=g-range-open]",
        "[data-testid=g-range-calendar]",
        "the range calendar with quick ranges",
    ),
    (
        "[data-testid=g-range-plain-open]",
        "[data-testid=g-range-plain-calendar]",
        "the range calendar",
    ),
    (
        "[data-testid=g-menu-open]",
        "[data-testid=g-menu]",
        "the menu",
    ),
    (
        "[data-testid=g-popover-open]",
        "[data-testid=g-popover]",
        "the popover",
    ),
    (
        "[data-testid=g-tooltip-target]",
        "#g-tooltip",
        "the tooltip",
    ),
    (
        "[data-testid=g-modal-open]",
        "[data-testid=g-modal]",
        "the dialog",
    ),
    (
        "[data-testid=g-drawer-open]",
        "[data-testid=g-drawer]",
        "the sheet",
    ),
];

/// Every popover of the gallery, opened, checked and closed with Escape.
pub(crate) async fn gallery_popovers(
    a: &Admin,
    found: &mut Vec<String>,
) -> Result<(), String> {
    for (open, shown, name) in GALLERY {
        let look = async {
            a.goto("/admin/components").await?;
            a.wait("[data-testid=gallery]").await?;
            a.wait_until("the page to settle", SETTLED).await?;
            match open.strip_prefix("type:") {
                Some(field) => a.set_value(field, "a").await?,
                None => a.click(open).await?,
            }
            a.wait(shown).await?;
            a.settled().await?;
            a.axe().await
        };
        look_at(found, &format!("/admin/components with {name} open"), look).await?;
    }
    Ok(())
}
