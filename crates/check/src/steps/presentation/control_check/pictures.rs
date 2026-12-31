//! The review pictures of the control check (issue #270), taken only when the run asks for them (`HEADLA_CHECK_SHOTS`): the fields this
//! issue changed, at 1440 and 390 px in the light theme. The number and the slider hold text that is not a value (kept, marked, with the
//! message under it, which is whole and clear of the field's other words); the Markdown field shows its guide link, a 44 px target on a phone.

use super::invalid::typed_and_left;
use super::judge::kept_invalid;
use super::Field;
use crate::driver::Admin;
use crate::target::Target;
use headla::libs::core::presentation::controls;

/// The fields in the pictures: the control, and whether its wrong text is typed first.
const SHOWN: [(&str, bool); 3] = [("number", true), ("slider", true), ("markdown", false)];

/// The widths of the pictures, with the height of the window.
const SIZES: [(u32, u32); 2] = [(1440, 900), (390, 844)];

/// Is every message under the field whole (no text past its right edge) and clear of the other words of the field (no overlap)?
const WHOLE: &str = "(w => { const over = (a, b) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom; \
    const words = [...w.querySelectorAll('*')].filter(e => !e.children.length && e.innerText && e.innerText.trim()); \
    return [...w.querySelectorAll('.error-text')].every(m => m.scrollWidth <= m.clientWidth + 1 && \
      words.every(e => e === m || m.contains(e) || !over(m.getBoundingClientRect(), e.getBoundingClientRect()))); })";

/// Take the pictures in a browser of each width; nothing when the run asks for none.
pub async fn take(t: &Target, token: &str, base: &str) -> Result<(), String> {
    if crate::env::review_shot("control-check").is_none() {
        return Ok(());
    }
    for (w, h) in SIZES {
        let a = Admin::open_sized(base, w, h, false).await?;
        let done = at_width(&a, t, token, w).await;
        a.close().await;
        done?;
    }
    Ok(())
}

async fn at_width(a: &Admin, t: &Target, token: &str, width: u32) -> Result<(), String> {
    a.goto("/admin/").await?;
    a.sign_in("admin@example.com", crate::password::demo()).await?;
    for (control, wrong) in SHOWN {
        let c = controls::rules_shared().get(control).ok_or(format!("no {control} control"))?;
        let f = Field::new(a, t, token, c.id(), c.script());
        f.open_new().await?;
        if wrong {
            let typed = *f.script.invalid.first().ok_or(format!("{control} has no invalid text"))?;
            let seen = typed_and_left(&f, (f.script.entry, typed), false).await?;
            kept_invalid(typed, &seen).map_err(|e| format!("{control} at {width} px: {e}"))?;
            if !a.eval::<bool>(&format!("({WHOLE})(document.querySelector({:?}))", f.wrapper())).await? {
                return Err(format!("{control} at {width} px: the message under the field is cut or covers other words of the field"));
            }
        }
        if let Some(path) = crate::env::review_shot(&format!("control-check-{control}-{width}")) {
            a.screenshot_of(&format!("document.querySelector({:?})", f.wrapper()), &path).await?;
        }
    }
    Ok(())
}
