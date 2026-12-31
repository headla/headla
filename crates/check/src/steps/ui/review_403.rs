//! The pictures of the text-like controls for the look review of issue #403: each control of the gallery is saved in each of its
//! states at 1440 and 390 px to `shots/review-403/headla-<name>-<width>.png`, beside the reference pictures of the same states
//! (`shots/review-403/mantine-<reference>-<width>.png`, made by `crates/check/look/review-403/make.sh` from the reference page kept
//! beside it and kept in `crates/check/look/review-403/pictures/`), so the two are compared one by one. The step copies every
//! reference beside its picture, and a missing one fails it with its name and that script (issue #520). Outside CI the step makes
//! the references again first when the kept page changed since they were made (`review_403_refs.rs`, issue #517). At each width
//! the step also measures the rules of the review (`review_403_rules.rs`), and at 1440 px the border a hovered control takes. The
//! closest step is `review_342` in `review_342.rs`, which takes no pictures of controls; this step is a file of its own because the
//! look review names the controls and their pictures, not the pages they stand on.

use super::review_403_make::make;
use super::review_403_refs::{ensure, pair, REFERENCES};
use super::review_403_rules::{border_of, HOVERED, KEPT, RULES, WRONG};
use crate::driver::Admin;
use std::path::Path;

crate::steps::auto_step!("ui-review-403", 381, |c, r| {
    if let Some(admin) = c.admin {
        // The window is put back to 1280 by 800 whatever happened, as the other review steps leave it.
        let seen = pictures(admin).await;
        let back = admin.resize(1280, 800).await;
        match seen.and_then(|d| back.map(|()| d)) {
            Ok(d) => r.record("ui-review-403", true, d),
            Err(e) => r.record("ui-review-403", false, e),
        }
    }
});

/// How a control is shown in its picture: as it is, with the mouse over it, or focused.
#[derive(Clone, Copy, PartialEq)]
enum State {
    Plain,
    Hover,
    Focus,
}

/// Each picture: its name, the name of its reference picture, the gallery's test id of the control and its state. A typed text box
/// (email, web address, phone, search) has the parts of the text box, so its reference is the text box's.
const PAIRS: [(&str, &str, &str, State); 30] = [
    ("text-input", "text-input", "g-text", State::Plain),
    ("text-input-empty", "text-input", "g-text-empty", State::Plain),
    ("text-input-error", "text-input-error", "g-text-error", State::Plain),
    ("text-input-disabled", "text-input-disabled", "g-text-disabled", State::Plain),
    ("text-input-hover", "text-input-hover", "g-text-empty", State::Hover),
    ("text-input-focus", "text-input-focus", "g-text-empty", State::Focus),
    ("email-input", "text-input", "g-email", State::Plain),
    ("url-input", "text-input", "g-url", State::Plain),
    ("tel-input", "text-input", "g-tel", State::Plain),
    ("search-input", "text-input", "g-search", State::Plain),
    ("textarea", "textarea", "g-area", State::Plain),
    ("textarea-error", "textarea-error", "g-textarea-invalid", State::Plain),
    ("textarea-disabled", "textarea-disabled", "g-textarea-disabled", State::Plain),
    ("textarea-focus", "textarea-focus", "g-area", State::Focus),
    ("number-input", "number-input", "g-number", State::Plain),
    ("number-input-error", "number-input-error", "g-number-invalid", State::Plain),
    ("number-input-disabled", "number-input-disabled", "g-number-disabled", State::Plain),
    ("number-input-focus", "number-input-focus", "g-number", State::Focus),
    ("password-input", "password-input", "g-password", State::Plain),
    ("password-input-error", "password-input-error", "g-password-invalid", State::Plain),
    ("password-input-disabled", "password-input-disabled", "g-password-disabled", State::Plain),
    ("password-input-focus", "password-input-focus", "g-password", State::Focus),
    ("pin-input", "pin-input", "g-pin", State::Plain),
    ("pin-input-error", "pin-input-error", "g-pin-invalid", State::Plain),
    ("pin-input-disabled", "pin-input-disabled", "g-pin-disabled", State::Plain),
    ("pin-input-focus", "pin-input-focus", "g-pin-0", State::Focus),
    ("file-input", "file-input", "g-file", State::Plain),
    ("file-input-error", "file-input-error", "g-file-invalid", State::Plain),
    ("file-input-disabled", "file-input-disabled", "g-file-disabled", State::Plain),
    ("file-input-hover", "file-input-hover", "g-file", State::Hover),
];

/// The widths of the pictures, with the height of the window at each.
const SIZES: [(u32, u32); 2] = [(1440, 900), (390, 844)];

/// The folder of the pictures and of their references.
const FOLDER: &str = "shots/review-403";

/// What the step changes on the page while it runs, all of it taken off again. The admin's Content-Security-Policy refuses a
/// `<style>` element put in by script, so each change is an inline property set through the CSSOM, which it allows. Borders change
/// at once while the step reads them (a box eases its border in over 0.12 s otherwise), and the gallery's captions are hidden
/// while the pictures are taken, so a caption above a field is never cut in half at the top of a picture.
const STILL: &str = "(document.querySelectorAll('*').forEach(e => e.style.setProperty('transition', 'none', 'important')), true)";
const UNSTYLE: &str = "(document.querySelectorAll('*').forEach(e => e.style.removeProperty('transition')), \
    document.querySelectorAll('.demo-label').forEach(e => e.style.removeProperty('visibility')), true)";
const SHOW_CAPTIONS: &str = "(document.querySelectorAll('.demo-label').forEach(e => e.style.removeProperty('visibility')), true)";
const HIDE_CAPTIONS: &str = "(document.querySelectorAll('.demo-label').forEach(e => e.style.visibility = 'hidden'), true)";

/// Every reference picture the pairs ask for, at each width.
pub(super) fn wanted() -> Vec<(&'static str, u32)> {
    PAIRS
        .iter()
        .flat_map(|(_, reference, _, _)| SIZES.iter().map(move |(width, _)| (*reference, *width)))
        .collect()
}

/// Every reference picture, made from the kept page, put beside the step's own pictures. Outside CI they are made first when the
/// kept page changed since they were made (minutes, so it runs off the runtime's threads); one that is missing is the fault.
async fn references() -> Result<(), String> {
    let required = crate::env::get("CI").is_err();
    let kept = Path::new(REFERENCES);
    tokio::task::spawn_blocking(move || ensure(kept, &wanted(), required, make))
        .await
        .map_err(|e| format!("making the reference pictures stopped: {e}"))??;
    pair(kept, Path::new(FOLDER), &wanted())
}

/// The pictures of every control at both widths, each beside its reference, and the measured rules at each; the step's styles
/// come off whatever happened.
async fn pictures(a: &Admin) -> Result<String, String> {
    let refs = references().await;
    a.goto("/admin/components").await?;
    a.wait("[data-testid=gallery]").await?;
    a.eval::<bool>(STILL).await?;
    let seen = widths(a).await;
    let off = a.eval::<bool>(UNSTYLE).await;
    // Headla's pictures are taken even when a reference is missing, so the review still has them.
    seen.and_then(|d| off.map(|_| d)).and_then(|d| refs.map(|()| d))
}

/// The rules and the pictures at each width.
async fn widths(a: &Admin) -> Result<String, String> {
    for (width, height) in SIZES {
        a.resize(width, height).await?;
        // Again at each width: a control drawn anew after the resize has no inline style yet.
        a.eval::<bool>(STILL).await?;
        a.eval::<bool>(SHOW_CAPTIONS).await?;
        let broken: Vec<String> = a.eval(RULES).await?;
        if !broken.is_empty() {
            return Err(format!("at {width} px: {}", broken.join("; ")));
        }
        if width > 600 {
            hovered(a).await?;
        }
        a.eval::<bool>(HIDE_CAPTIONS).await?;
        shoot(a, width).await?;
    }
    Ok(format!(
        "{} pictures at 1440 and 390 px, each beside its reference; the measured rules hold at both",
        PAIRS.len()
    ))
}

/// Move the mouse onto a control after scrolling it to the middle of the window: scrolled only as far as needed, a control above
/// would sit under the sticky page header, and the mouse would land on the header. The page draws a frame after the scroll and
/// after the move, so the hover state is in place before a border is read.
async fn hover_on(a: &Admin, selector: &str) -> Result<(), String> {
    let centre = format!(
        "(document.querySelector('{selector}').scrollIntoView({{ block: 'center', behavior: 'instant' }}), true)"
    );
    a.eval::<bool>(&centre).await?;
    a.frames(2).await?;
    a.hover(selector).await?;
    a.frames(2).await
}

/// The border of a control once it has stopped changing: read frame by frame until two reads agree (at most ten frames).
async fn still_border(a: &Admin, testid: &str) -> Result<String, String> {
    let mut last: String = a.eval(&border_of(testid)).await?;
    for _ in 0..10 {
        a.frames(1).await?;
        let now: String = a.eval(&border_of(testid)).await?;
        if now == last {
            break;
        }
        last = now;
    }
    Ok(last)
}

/// The border every control takes under the mouse: darker than its own, and one colour for all of them. The border at rest is read
/// once the box has stopped changing, as every hovered one is: the mouse may have been over the box when the step began (issue #553).
async fn hovered(a: &Admin) -> Result<(), String> {
    a.hover("[data-testid=gallery-text] .card-title").await?;
    a.wait_until(
        "the mouse off the text box",
        "(e => !(e.closest('.field-box') || e).matches(':hover'))(document.querySelector('[data-testid=g-text-empty]'))",
    )
    .await?;
    let rest = still_border(a, "g-text-empty").await?;
    let mut seen = Vec::new();
    for testid in HOVERED {
        hover_on(a, &format!("[data-testid={testid}]")).await?;
        seen.push(still_border(a, testid).await?);
    }
    hover_on(a, "[data-testid=g-text-disabled]").await?;
    let disabled = still_border(a, "g-text-disabled").await?;
    for testid in KEPT.iter().chain(WRONG.iter()) {
        let own: String = a.eval(&border_of(testid)).await?;
        hover_on(a, &format!("[data-testid={testid}]")).await?;
        let under = still_border(a, testid).await?;
        if under != own {
            return Err(format!("{testid} loses its border {own} under the mouse ({under})"));
        }
    }
    a.hover("[data-testid=gallery-text] .card-title").await?;
    if seen.iter().any(|c| *c == rest || *c != seen[0]) || disabled != rest {
        return Err(format!(
            "the hovered borders are {} (at rest {rest}, a disabled box {disabled})",
            seen.join(", ")
        ));
    }
    Ok(())
}

/// The pictures of every pair at one width, each control in its state.
async fn shoot(a: &Admin, width: u32) -> Result<(), String> {
    for (name, _, testid, state) in PAIRS {
        let found = format!("document.querySelector('[data-testid={testid}]')");
        a.eval::<bool>(&format!("({found}.scrollIntoView({{ block: 'center' }}), true)"))
            .await?;
        match state {
            State::Hover => hover_on(a, &format!("[data-testid={testid}]")).await?,
            State::Focus => a.eval::<bool>(&format!("({found}.focus(), true)")).await.map(|_| ())?,
            State::Plain => {}
        }
        let element = format!("{found}?.closest('.field')");
        let path = format!("{FOLDER}/headla-{name}-{width}.png");
        a.screenshot_of(&element, Path::new(&path)).await?;
        match state {
            State::Hover => a.hover("[data-testid=gallery-text] .card-title").await?,
            State::Focus => a.eval::<bool>(&format!("({found}.blur(), true)")).await.map(|_| ())?,
            State::Plain => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::review_403_refs::{made, missing, MAKE};
    use super::*;

    // The closest test is `a_missing_reference_fails_the_step_and_is_named` in `review_403_refs_tests.rs`, which makes a folder of
    // its own; this reads the reference page and pictures kept in the repository, so every machine that runs the step (the build
    // machine and CI) has every reference it asks for, made from the page as it is kept now (issue #517).
    #[test]
    fn the_kept_reference_page_makes_every_reference() {
        // The step runs from the root of the repository (its pictures go to `shots/`) and reads `REFERENCES` from there, so the
        // test reads the very same path from the root, two folders above this crate.
        let root = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert!(root.join("Cargo.lock").is_file(), "{} is not the root of the repository", root.display());
        assert_eq!(missing(&root.join(REFERENCES), &wanted()), Vec::<String>::new());
        assert!(made(&root.join(REFERENCES)), "the kept pictures show an older reference page: make them again with {MAKE}");
        let page = include_str!("../../../look/review-403/app.jsx");
        for (_, reference, _, _) in PAIRS {
            assert!(page.contains(&format!("data-ref=\"{reference}\"")), "the reference page has no {reference}");
        }
        let make = include_str!("../../../look/review-403/make.sh");
        assert!(make.contains("node run.mjs") && make.contains("npm ci"), "make.sh does not run the reference page");
        assert!(make.contains("NODE_VERSION=24.22.3") && make.contains("sha256sum -c"), "make.sh fetches no pinned Node.js");
        assert!(make.trim_end().ends_with("> \"$here/pictures/made-from.txt\""), "make.sh marks the references made only at its end");
        assert!(make.contains("mktemp -d") && make.contains("mv -T"), "make.sh unpacks Node.js beside other runs and puts it in place in one step");
        assert!(make.contains("sources=\"app.jsx index.html run.mjs package.json package-lock.json\""), "make.sh checks the page's sources");
        assert!(MAKE.ends_with("look/review-403/make.sh"));
    }
}
