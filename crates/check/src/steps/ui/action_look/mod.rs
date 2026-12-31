//! The look of the action and feedback components (issue #407), measured in the components gallery: the buttons and icon buttons
//! (every variant, disabled, the sizes, with an icon, danger, loading, the ground under the pointer and the keyboard focus ring), the
//! badges (variants and sizes), the data table (its toolbar with a search box, the bulk bar, sort arrows, column headings, a chosen
//! row and the pages), the copy button (its copied example and tooltip), the keys, the alerts (one height per row, a closable one)
//! and the messages. Card names are labels, not code names, and a card's description never leaves one word alone on its last line.
//! The presses are in `press.rs`; at 390 px every control of these demos is a 44 px target.
//!
//! Each part of the page is measured by its own script in `look/` (with the shared helpers of `look/kit.js`), so no measure grows
//! into one long function.
//!
//! A step of its own: the closest step is the gallery sweep in `gallery.rs` (`gallery_popovers`), which opens the gallery's popovers
//! only to run axe-core on each from inside the accessibility sweep; measuring parts needs the window sizes, the pointer, the keys
//! and the clicks of a step of its own (the overlay step of issue #406 is the same kind of step for other components).

mod pointer;
mod press;

use crate::driver::Admin;
use crate::steps::ui::a11y::SETTLED;

// The step this folder defines: it carries its own `run`, so no list names it (issue #295).
crate::steps::auto_step!("action-look", 208, |c, r| {
    if let Some(admin) = c.admin {
        match run(admin).await {
            Ok(d) => r.record("action-look", true, d),
            Err(e) => r.record("action-look", false, format!("{e} (at {})", admin.path().await)),
        }
    }
});

/// The shared helpers every measure gets.
const KIT: &str = include_str!("look/kit.js");

/// The measures by part.
const LOOKS: [(&str, &str); 13] = [
    ("buttons", include_str!("look/buttons.js")),
    ("cards", include_str!("look/cards.js")),
    ("danger", include_str!("look/danger.js")),
    ("icons", include_str!("look/icons.js")),
    ("badges", include_str!("look/badges.js")),
    ("table", include_str!("look/table.js")),
    ("pages", include_str!("look/pages.js")),
    ("copy", include_str!("look/copy.js")),
    ("kbd", include_str!("look/kbd.js")),
    ("alerts", include_str!("look/alerts.js")),
    ("notes", include_str!("look/notes.js")),
    ("focus", include_str!("look/focus.js")),
    ("phone", include_str!("look/phone.js")),
];

/// The parts measured at 1440 px as the page opens.
const PARTS: [&str; 11] = ["buttons", "cards", "danger", "icons", "badges", "table", "pages", "copy", "kbd", "alerts", "notes"];

/// The script that measures `part` and gives back its faults.
fn script(part: &str) -> Result<String, String> {
    let (_, look) = LOOKS.iter().find(|(name, _)| *name == part).ok_or(format!("no measure called {part}"))?;
    Ok(format!("(() => {{ const k = ({KIT})(); ({look})(k); return k.faults; }})()"))
}

/// The faults of one part, as one error.
pub(super) async fn measure(a: &Admin, part: &str) -> Result<(), String> {
    a.frames(2).await?;
    let faults: Vec<String> = a.eval(&script(part)?).await?;
    if faults.is_empty() {
        Ok(())
    } else {
        Err(format!("{part}: {}", faults.join("; ")))
    }
}

pub(super) async fn gallery(a: &Admin) -> Result<(), String> {
    a.goto("/admin/components").await?;
    a.wait("[data-testid=gallery-buttons]").await?;
    a.wait_until("the page to settle", SETTLED).await
}

/// At 390 px every control of these demos is a 44 px target; the window is as it was afterwards.
async fn phone(a: &Admin) -> Result<(), String> {
    a.at_phone(async || {
        gallery(a).await?;
        measure(a, "phone").await
    })
    .await
}

async fn run(a: &Admin) -> Result<String, String> {
    gallery(a).await?;
    for part in PARTS {
        measure(a, part).await?;
    }
    pointer::hovers(a).await?;
    pointer::focus(a).await?;
    press::presses(a).await?;
    phone(a).await?;
    Ok("the buttons and icon buttons (every variant, disabled, danger with 4.5:1 words, under the pointer, with the keyboard focus ring), badges, table headings, chosen row and pages, keys, alerts and messages have their measures; the copy buttons say Copied (the icon-only one by its name) and go back; a closed alert goes; a message closes from the keyboard; a search shows its matches from the first page; at 390 px every control is a 44 px target".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_has_a_measure_and_an_unknown_part_is_refused() {
        for part in PARTS.iter().chain(&["focus", "phone"]) {
            assert!(script(part).is_ok_and(|s| s.contains("k.faults")), "{part}");
        }
        assert!(script("nothing").is_err());
    }
}
