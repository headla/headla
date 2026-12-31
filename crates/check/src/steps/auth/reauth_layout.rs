//! The layout rules on the account page of the `reauth-field` step (issue #1061): "Turn off" and "Make new recovery codes" are as wide as
//! each other (and as "Change password" on a phone), and every other rule of the layout check holds on the page. A file of its own,
//! because `reauth_field.rs` is at the 300-line limit.

use crate::driver::Admin;

/// The two columns of the off form (the password and the code) end at one height when they stand side by side.
const COLUMN_ENDS: &str = "(() => { const f = [...document.querySelectorAll('.tf-fields > .field, .tf-fields > *')].filter(e => e.getBoundingClientRect().height > 0); if (f.length < 2) return 'ok';
  const a = f[0].getBoundingClientRect(), b = f[1].getBoundingClientRect(); if (b.top > a.bottom - 4) return 'ok'; // stacked on a phone
  return Math.abs(a.bottom - b.bottom) <= 2 ? 'ok' : `the password column ends at ${Math.round(a.bottom)} px, the code column at ${Math.round(b.bottom)} px`; })()";

/// The faults of the page that is open at `width` px, as an error.
pub(super) async fn holds(a: &Admin, width: u32) -> Result<(), String> {
    // The marks that say which buttons are as wide as each other are on the page: three on a phone ("Change password" and the two of the
    // card), two beside it on a wide window. Without them the rule `columns` would pass whatever the buttons looked like.
    let (kind, want) = if width <= 600 { ("account-wide", 3) } else { ("tf-action", 2) };
    let marked = a.count(&format!("[data-same-width={kind}]")).await;
    if marked != want {
        return Err(format!("the account page at {width} px has {marked} buttons marked \"{kind}\" (want {want})"));
    }
    // Issue #1169: side by side, the password and the code end at one height (the code's link and the password's error use one line).
    let ends: String = a.eval(COLUMN_ENDS).await?;
    if ends != "ok" {
        return Err(format!("the off form at {width} px: {ends}"));
    }
    let faults: Vec<String> = a.eval(&crate::steps::ui::faults::audit::script()).await?;
    if faults.is_empty() {
        return Ok(());
    }
    Err(format!("the account page at {width} px: {}", faults.join("; ")))
}
