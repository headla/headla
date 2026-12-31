//! The look of the overlays and the navigation (issue #406), measured in the components gallery: the parts, proportions and
//! spacing of the tabs, the breadcrumbs, the header and the sidebar (`nav_look.js`), then of the menu, the popover, the tooltip,
//! the dialog and the sheet, each opened in turn (`overlay_look.js`). The hover states are measured with the pointer over the part:
//! a tab, a breadcrumb link, the disabled item of the menu, and a link of the sidebar, chosen and not. The menu is also driven by
//! the keyboard: the arrow keys pass over its disabled item and Escape gives the focus back to its button. At 390 px the tabs, the
//! breadcrumb links and the items of an open menu are 44 px targets, a long breadcrumb title wraps whole, no open overlay covers another demo
//! and the short dialog is a card over the dimmed page.
//!
//! A file of its own: the closest step is the gallery sweep in `gallery.rs` (`gallery_popovers`), which opens the same
//! overlays but only runs axe-core on each, in both colour schemes, from inside the accessibility sweep; measuring the parts
//! needs the window sizes, the pointer and the keyboard of a step of its own.

use crate::driver::Admin;
use crate::steps::ui::a11y::SETTLED;

crate::steps::auto_step!("overlay-look", 207, |c, r| {
    if let Some(admin) = c.admin {
        match run(admin).await {
            Ok(d) => r.record("overlay-look", true, d),
            Err(e) => r.record("overlay-look", false, format!("{e} (at {})", admin.path().await)),
        }
    }
});

/// The measures of the overlays, one part at a time.
const OVERLAYS: &str = include_str!("overlay_look.js");
/// The measures of the navigation and the shell.
const NAV: &str = include_str!("nav_look.js");
/// The helpers both scripts measure with, handed to them when they run.
const KIT: &str = include_str!("look_kit.js");

/// The script that measures `part`.
fn script(part: &str) -> &'static str {
    if part == "static" || part == "phone" || part.starts_with("hover-") {
        NAV
    } else {
        OVERLAYS
    }
}

/// The faults of one part, as one error.
async fn measure(a: &Admin, part: &str) -> Result<(), String> {
    a.frames(2).await?;
    let faults: Vec<String> = a.eval(&format!("({})({part:?}, {KIT})", script(part))).await?;
    if faults.is_empty() {
        Ok(())
    } else {
        Err(format!("{part}: {}", faults.join("; ")))
    }
}

async fn gallery(a: &Admin) -> Result<(), String> {
    a.goto("/admin/components").await?;
    a.wait("[data-testid=gallery-navigation]").await?;
    a.wait_until("the page to settle", SETTLED).await
}

/// Bring `sel` to the middle of the window, so what it opens has room on every side.
async fn center(a: &Admin, sel: &str) -> Result<(), String> {
    a.eval::<bool>(&format!("(document.querySelector('{sel}').scrollIntoView({{ block: 'center' }}), true)")).await?;
    a.frames(2).await
}

/// Open what `open` opens (brought to the middle of the window first), wait for `shown`, measure `part`, close it with Escape.
async fn opened(a: &Admin, open: &str, shown: &str, part: &str) -> Result<(), String> {
    center(a, open).await?;
    a.click(open).await?;
    a.wait(shown).await?;
    shoot(a, part).await?;
    let seen = measure(a, part).await;
    a.press("Escape").await?;
    seen
}

/// With `HEADLA_CHECK_SHOTS` set: the picture of the open dialog or sheet, whole window, for the review of their titles (#1786).
async fn shoot(a: &Admin, part: &str) -> Result<(), String> {
    if !part.ends_with("modal") && part != "drawer" {
        return Ok(());
    }
    if let Some(path) = crate::env::review_shot(&format!("overlay-look-{part}")) {
        let whole = "({ scrollIntoView: () => {}, getBoundingClientRect: () => ({ left: 0, top: 0, width: innerWidth, height: innerHeight }) })";
        a.screenshot_scaled(whole, &path, 1.0).await?;
    }
    Ok(())
}

/// Put the pointer over `target`, then measure `part`.
async fn hovered(a: &Admin, target: &str, part: &str) -> Result<(), String> {
    a.hover(target).await?;
    measure(a, part).await
}

/// Point at the button of the tooltip, wait for the tooltip, measure `part`.
async fn tip(a: &Admin, part: &str) -> Result<(), String> {
    center(a, "[data-testid=g-tooltip-target]").await?;
    a.hover("[data-testid=g-tooltip-target]").await?;
    a.wait("#g-tooltip").await?;
    measure(a, part).await
}

/// The text of the element that has the focus.
async fn focused(a: &Admin) -> Result<String, String> {
    a.eval("(document.activeElement?.innerText || '').trim()").await
}

/// The arrow keys pass over the disabled item; Escape gives the focus back to the menu's button. The pointer over the
/// disabled item gives it no background.
async fn menu_keys(a: &Admin) -> Result<(), String> {
    center(a, "[data-testid=g-menu-open]").await?;
    a.click("[data-testid=g-menu-open]").await?;
    a.wait("[data-testid=g-menu]").await?;
    a.frames(2).await?;
    let mut seen = vec![focused(a).await?];
    for _ in 0..3 {
        a.press("ArrowDown").await?;
        seen.push(focused(a).await?);
    }
    hovered(a, "[data-testid=g-menu] .menu-item:disabled", "menu-hover-disabled").await?;
    a.press("Escape").await?;
    a.frames(1).await?;
    let back: bool = a.eval("document.activeElement?.dataset.testid === 'g-menu-open'").await?;
    let want = ["Settings", "Duplicate", "Delete the collection", "Settings"];
    if seen != want || !back {
        return Err(format!("the keys of the menu went {seen:?} (want {want:?}); the focus went back to its button: {back}"));
    }
    Ok(())
}

/// The links of the sidebar under the pointer, on a page whose link is chosen.
async fn sidebar(a: &Admin) -> Result<(), String> {
    a.goto("/admin/content/articles").await?;
    a.wait(".navbar .nav-link.active").await?;
    let idle: bool = a
        .eval("(() => { const l = [...document.querySelectorAll('.navbar .nav-link:not(.active)')].find(e => e.getBoundingClientRect().height > 0); l?.setAttribute('data-look', 'idle'); return !!l; })()")
        .await?;
    if !idle {
        return Err("the sidebar has no link besides the chosen one".into());
    }
    hovered(a, "[data-look=idle]", "hover-nav").await?;
    hovered(a, ".navbar .nav-link.active", "hover-nav-active").await
}

/// A click on the disabled Archive tab leaves the open tab open: the tab that has `aria-selected` stays the same.
async fn disabled_tab(a: &Admin) -> Result<(), String> {
    const OPEN: &str = "document.querySelector('[data-testid=g-tabs] [aria-selected=true]')?.dataset.testid || ''";
    let before: String = a.eval(OPEN).await?;
    a.click("[data-testid=g-tab-archive]").await?;
    a.frames(2).await?;
    let after: String = a.eval(OPEN).await?;
    if before.is_empty() || after != before {
        return Err(format!("a click on the disabled Archive tab moved the open tab from {before:?} to {after:?}"));
    }
    Ok(())
}

/// At 390 px: the targets, the long breadcrumb and the header, then each overlay open; the window is as it was afterwards.
async fn phone(a: &Admin) -> Result<(), String> {
    a.at_phone(async || {
        gallery(a).await?;
        measure(a, "phone").await?;
        opened(a, "[data-testid=g-menu-open]", "[data-testid=g-menu]", "phone-menu").await?;
        opened(a, "[data-testid=g-popover-open]", "[data-testid=g-popover]", "phone-popover").await?;
        tip(a, "phone-tooltip").await?;
        opened(a, "[data-testid=g-modal-open]", "[data-testid=g-modal]", "phone-modal").await
    })
    .await
}

async fn run(a: &Admin) -> Result<String, String> {
    gallery(a).await?;
    measure(a, "static").await?;
    disabled_tab(a).await?;
    hovered(a, "[data-testid=g-tab-messages]", "hover-tab").await?;
    hovered(a, "[data-testid=g-breadcrumbs] a", "hover-crumb").await?;
    opened(a, "[data-testid=g-menu-open]", "[data-testid=g-menu]", "menu").await?;
    menu_keys(a).await?;
    opened(a, "[data-testid=g-popover-open]", "[data-testid=g-popover]", "popover").await?;
    tip(a, "tooltip").await?;
    opened(a, "[data-testid=g-modal-open]", "[data-testid=g-modal]", "modal").await?;
    opened(a, "[data-testid=g-drawer-open]", "[data-testid=g-drawer]", "drawer").await?;
    sidebar(a).await?;
    phone(a).await?;
    Ok("the tabs (a click on the disabled one opens nothing), breadcrumbs, header and sidebar (their hover states too), the menu (its keys pass over a disabled item), the popover, the tooltip, the dialog and the sheet have their measures; at 390 px the targets are 44 px, a long breadcrumb title wraps whole, no overlay covers another demo and the short dialog is a card".into())
}
