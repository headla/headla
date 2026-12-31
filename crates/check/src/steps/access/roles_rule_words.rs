//! The condition words of the rule builder are readable in full (issue #1427): a row is opened with each of the seven words, and the
//! text of the field, the condition and the value box is not cut (`scrollWidth` against `clientWidth`), at 1440 px and at 390 px.
//! The field and the condition box are as wide as each other, and the room for the text in the field box is at least the 80 px the
//! condition box had before #1343 (issue #1495: measured on the trigger without its padding, not on the whole box).

use crate::driver::Admin;

/// The first row of the rule: for the field, the condition and the value box (when there is one), whether its text is cut off, and
/// the widths of the field and the condition box.
const CUT: &str = "(() => { const q = s => document.querySelector(`[data-testid=panel-items-rule-${s}-0]`); \
    const text = id => { const b = q(id)?.closest('.select-box, .field-box'); return b ? [...b.querySelectorAll('.select-value, .select-placeholder, input')].some(e => e.scrollWidth > e.clientWidth + 1) : false; }; \
    const wide = id => Math.round(q(id).closest('.select-box, .field-box').getBoundingClientRect().width); \
    const room = id => { const t = q(id).closest('.select-box, .field-box').querySelector('.select-trigger'); const s = getComputedStyle(t); \
        return Math.floor(t.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight)); }; \
    return { cut: ['field', 'op', 'value'].filter(text), field: wide('field'), op: wide('op'), room: room('field') }; })()";

/// The room for the text of the field box before #1343 gave the condition its own box, in px.
const OLD_ROOM: i64 = 80;

#[derive(serde::Deserialize)]
struct Cut {
    cut: Vec<String>,
    field: i64,
    op: i64,
    room: i64,
}

/// Opens the first row with each condition word, at 1440 px and at 390 px; the row is put back to "is" and the window to 1280 px.
pub(super) async fn rule_words(a: &Admin) -> Result<String, String> {
    let (mut widest, mut least) = (0, i64::MAX);
    for (width, height) in [(1440u32, 900u32), (390, 844)] {
        a.resize(width, height).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {width}")).await?;
        for word in ["is", "is_not", "contains", "is_empty", "is_not_empty", "before", "after"] {
            a.choose("[data-testid=panel-items-rule-op-0]", word).await?;
            a.settled().await?;
            let c: Cut = a.eval(CUT).await?;
            if !c.cut.is_empty() || (c.field - c.op).abs() > 1 || c.room < OLD_ROOM {
                return Err(format!(
                    "at {width} px with the condition {word:?} the text of {:?} is cut off, the field is {} px wide and the condition {} px, and the text of the field has {} px of room (at least {OLD_ROOM} px)",
                    c.cut, c.field, c.op, c.room
                ));
            }
            widest = widest.max(c.op);
            least = least.min(c.room);
        }
    }
    // The pictures of the rule builder with the longest word, at 1440 px and 390 px.
    a.choose("[data-testid=panel-items-rule-op-0]", "is_not_empty").await?;
    let dir = crate::shots::review_dir(1427).await?;
    for (width, height) in [(1440u32, 900u32), (390, 844)] {
        a.resize(width, height).await?;
        a.wait_until("the layout", &format!("window.innerWidth === {width}")).await?;
        a.eval::<bool>("(document.querySelector('[data-testid=panel-items-rule]').scrollIntoView({ block: 'center' }), true)").await?;
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        a.screenshot(&dir.join(format!("rule-words-{width}x{height}.png"))).await?;
    }
    a.resize(1280, 800).await?;
    a.choose("[data-testid=panel-items-rule-op-0]", "is").await?;
    Ok(format!("every condition word of the rule builder (is, is not, contains, is empty, is not empty, is before, is after) is readable in full at 1440 and 390 px; the field and the condition box are as wide as each other (up to {widest} px), and the text of the field has at least {least} px of room"))
}
