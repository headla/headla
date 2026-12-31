//! Issue #884: no box on the account page offers a choice that changes nothing. Turning two-factor sign-in on or off always ends the
//! person's other sessions (#781), so the setup form has no box and says so in one dimmed line, and the off form says it under
//! "Turn off"; its one box ("Also sign out my other sessions") sits with "Make new recovery codes", the only button it still changes.
//! Issue #791 (look review): the two buttons share one row, at one height (on a phone they are one under the other, of one width),
//! and the off line sits under them, starting at their left edge, and names "turning it off" so it does not read as the effect of both buttons.
//! The closest step is `twofactor` (`twofactor.rs`), which calls these checks in its own flow; they are here because that file is at
//! the length limit. Pictures at 1440 px and 390 px go to `shots/review-884/`.

use crate::driver::Admin;
use crate::steps::items::form_rows::wraps;
use serde_json::Value;

const NOTE: &str = "Your other sessions will be signed out.";
/// The off form's line sits under both buttons, so it names the button it speaks of (issue #791).
const OFF_NOTE: &str = "Turning it off also signs out your other sessions.";

/// What the setup form shows: the box is gone, the line is there, dimmed and whole.
const SETUP_FACTS: &str = r#"(() => {
  const note = document.querySelector('[data-testid=twofactor-others-note]');
  const enable = document.querySelector('[data-testid=twofactor-enable]');
  return {
    boxes: document.querySelectorAll('[data-testid=twofactor-end-others], [role=checkbox]').length,
    text: note ? note.innerText.trim() : null,
    dimmed: !!note && note.classList.contains('dimmed'),
    whole: !!note && note.scrollWidth <= note.clientWidth + 1 && note.getBoundingClientRect().right <= innerWidth,
    above: !!note && !!enable && note.getBoundingClientRect().bottom <= enable.getBoundingClientRect().top,
    overflow: document.scrollingElement.scrollWidth > innerWidth,
  };
})()"#;

/// What the off form shows: the two buttons in one row of one height, the line under that row, the box with "Make new recovery codes".
const OFF_FACTS: &str = r#"(() => {
  const q = (s) => document.querySelector(`[data-testid=${s}]`);
  const [off, note, box, codes] = ['tf-disable', 'tf-disable-note', 'tf-end-others', 'tf-new-codes'].map(q);
  if (!off || !note || !box || !codes) return { missing: [off, note, box, codes].map((e) => !!e) };
  const [o, n, b, c] = [off, note, box, codes].map((e) => e.getBoundingClientRect());
  return {
    text: note.innerText.trim(),
    dimmed: note.classList.contains('dimmed'),
    under: n.top >= Math.max(o.bottom, c.bottom) - 1 && Math.abs(n.left - c.left) <= 1,
    // Wide: one row of one height. A phone is too narrow for both words in one row: one under the other, each the full width.
    oneRow: innerWidth > 900 ? Math.abs(o.top - c.top) <= 1 && Math.abs(o.height - c.height) <= 1 && o.left > c.right
      : Math.abs(o.width - c.width) <= 1 && Math.abs(o.left - c.left) <= 1 && o.top >= c.bottom,
    whole: note.scrollWidth <= note.clientWidth + 1 && n.right <= innerWidth,
    boxes: document.querySelectorAll('[role=checkbox]').length,
    withCodes: box.parentElement.contains(codes),
    boxAboveCodes: b.bottom <= c.top + 1 || b.right <= c.left + 1,
    // Review round 3 of #29: the code's link is the size of the password's error and underlined. The link's distance to the box under
    // it on a phone is checked by OFF_FORM_LINES in reauth_field.rs (issue #791).
    link: (() => {
      const sw = document.querySelector('.tf-fields .code-switch'), err = document.querySelector('.tf-fields .error-text');
      if (!sw) return false;
      const r = document.createRange(); r.selectNodeContents(sw); const text = r.getBoundingClientRect();
      const css = getComputedStyle(sw);
      return css.textDecorationLine.includes('underline') && (!err || getComputedStyle(err).fontSize === css.fontSize)
        && text.width > 0;
    })(),
    overflow: document.scrollingElement.scrollWidth > innerWidth,
  };
})()"#;

/// The setup form (the QR code is shown): no box, the line, pictures.
pub(super) async fn setup_form(a: &Admin) -> Result<(), String> {
    look(a, ("setup", SETUP_FACTS), |f| {
        f["boxes"] == 0 && f["text"] == NOTE && f["dimmed"] == true && f["whole"] == true && f["above"] == true
    })
    .await
}

/// The off form: both buttons in one row, the line under it, the one box with the new-codes button, pictures.
pub(super) async fn off_form(a: &Admin) -> Result<(), String> {
    look(a, ("off", OFF_FACTS), |f| {
        f["text"] == OFF_NOTE && f["dimmed"] == true && f["under"] == true && f["oneRow"] == true && f["whole"] == true
            && f["boxes"] == 1 && f["withCodes"] == true && f["boxAboveCodes"] == true && f["link"] == true
    })
    .await?;
    // Issue #2001: a label that wraps leaves the password box and the code boxes on one line.
    a.resize(1440, 900).await?;
    let kept = wraps(a, "two-factor", ".grid-2.tf-fields").await.map_err(|e| format!("the off form: {e}"));
    a.clear_size().await?;
    kept
}

/// Reads the facts of a form at 1440 px and 390 px (no sideways scroll at either), checks them and saves a picture of each.
async fn look(a: &Admin, (name, script): (&str, &str), good: impl Fn(&Value) -> bool) -> Result<(), String> {
    let dir = crate::shots::review_dir(884).await?;
    for (w, h) in [(1440u32, 900u32), (390, 844)] {
        a.resize(w, h).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {w}")).await?;
        let facts: Value = a.eval(script).await?;
        if !good(&facts) || facts["overflow"] != false {
            return Err(format!("the {name} form at {w} px: {facts}"));
        }
        // The card is far down the page: bring its line to the middle so the picture shows the form.
        a.eval::<bool>("(document.querySelector('[data-testid=twofactor-others-note], [data-testid=tf-disable-note]').scrollIntoView({ block: 'center' }), true)").await?;
        a.screenshot(&dir.join(format!("{name}-{w}x{h}.png"))).await?;
    }
    a.clear_size().await
}
