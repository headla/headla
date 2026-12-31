//! The state chip and the idle Save of the item page in every language of `admin/locales` (issue #1023), measured for the step `item-header`:
//! the chip draws each of its texts whole where its place has room and its short word whole in the least place it asks for, its place has one
//! width whatever it says, and the tooltip of an idle Save is the text of that language.

use super::head_words::{languages, Said, Words};
use crate::driver::Admin;

/// The article the head is measured on.
const ARTICLE: &str = "/admin/content/articles/1";

/// Make the state chip say `said` as the page would, in the place it has or (`least`) in the least place it asks for, and measure: the width of
/// the place, the width of the pill, the width of the words drawn in it, and whether they are the whole text.
fn chip_says(said: &Said, least: bool) -> String {
    let (text, short) = (&said.text, &said.short);
    format!("(() => {{ const c = document.querySelector('[data-testid=save-state]'), p = c.querySelector('.save-chip'), w = p.querySelector('.save-words'), was = [w.textContent, p.dataset.short];
      w.textContent = {text:?}; p.dataset.short = {short:?}; if ({least}) c.style.flex = '0 0 0px';
      const whole = getComputedStyle(w).position !== 'absolute', css = getComputedStyle(p), probe = document.createElement('span');
      probe.style.cssText = 'position:absolute;white-space:nowrap'; probe.style.font = css.font; probe.textContent = whole ? {text:?} : {short:?}; c.append(probe);
      const width = e => e.getBoundingClientRect().width, m = [width(c), width(p), width(probe), whole ? 1 : 0];
      probe.remove(); c.style.flex = ''; [w.textContent, p.dataset.short] = was; return m; }})()")
}

/// The most free room of the pill beside its words: 10 px inside and a border on each side, with a little to spare.
const PILL_ROOM: f64 = 24.0;

/// One text of the chip as it was drawn: the widths of its place, its pill and its words.
struct Drawn {
    words: String,
    place: f64,
    pill: f64,
    text: f64,
}

/// Every text of the chip is whole in a pill as wide as its words, and its place keeps one width, so nothing moves when the text changes.
fn one_width(at: &str, seen: &[Drawn]) -> Result<(), String> {
    let Some(first) = seen.first() else { return Err(format!("{at}: the state chip has no text")) };
    for d in seen {
        if d.pill > d.place + 0.5 || d.text > d.pill {
            return Err(format!("{at}: {:?} is {:.0}px in a pill of {:.0}px, and the place of the state chip is {:.0}px", d.words, d.text, d.pill, d.place));
        }
        if d.pill - d.text > PILL_ROOM {
            return Err(format!("{at}: the state chip has {:.0}px of free room beside {:?}", d.pill - d.text, d.words));
        }
        if (d.place - first.place).abs() > 1.0 {
            return Err(format!("{at}: the place of the state chip is {:.0}px wide with {:?} and {:.0}px with {:?}", first.place, first.words, d.place, d.words));
        }
    }
    Ok(())
}

/// Every text of the chip, drawn in the place it has (or in the least one).
async fn drawn(a: &Admin, words: &Words, least: bool) -> Result<Vec<Drawn>, String> {
    let mut seen = vec![];
    for said in &words.chip {
        let [place, pill, text, whole]: [f64; 4] = a.eval(&chip_says(said, least)).await?;
        let words = if whole > 0.0 { &said.text } else { &said.short };
        seen.push(Drawn { words: words.clone(), place, pill, text });
    }
    Ok(seen)
}

/// Is the chip beside the title (1 or 0), and where does the row of buttons end: how far the panel button is from the edge where the page ends
/// (the left one in a language written from right to left), and from the button before it.
const PLACED: &str = "(() => { const box = s => document.querySelector(s).getBoundingClientRect(), t = box('[data-testid=page-title]'), c = box('.save-chip');
  const bar = document.querySelector('[data-testid=action-bar]'), css = getComputedStyle(bar), b = bar.getBoundingClientRect(), g = box('[data-testid=toggle-aside]'), m = box('[data-testid=save-more]');
  const rtl = css.direction === 'rtl';
  return [c.top < t.bottom && c.bottom > t.top ? 1 : 0, rtl ? g.left - b.left - parseFloat(css.paddingLeft) : b.right - parseFloat(css.paddingRight) - g.right, rtl ? m.left - g.right : g.left - m.right]; })()";

/// On a tablet and a wide window the demo title is one line with the chip beside it, in every language. The buttons fill the row up to its end
/// on a phone and a wide window; on a tablet, in a row of their own, they stand one beside the other. `width` is the window's; the rest is what
/// [`PLACED`] measures.
fn placed(at: &str, width: u32, [beside, end, apart]: [f64; 3]) -> Result<(), String> {
    if width >= 768 && beside < 1.0 {
        return Err(format!("{at}: the state chip is not beside the title"));
    }
    if !(601..1101).contains(&width) && end.abs() > 1.5 {
        return Err(format!("{at}: the row of buttons ends {end:.0}px from the edge of the head"));
    }
    if apart > 16.5 {
        return Err(format!("{at}: the panel button stands alone, {apart:.0}px from Save"));
    }
    Ok(())
}

/// The saved article in one language, at a phone, a tablet and a wide window.
async fn speaks(a: &Admin, words: &Words) -> Result<(), String> {
    for (width, height) in [(390, 844), (768, 900), (1440, 900)] {
        let at = format!("{} at {width}px", words.tag);
        a.resize(width, height).await?;
        a.goto(ARTICLE).await?;
        a.wait("[data-testid=save]").await?;
        a.settled().await?;
        let tip: String = a.eval("document.querySelector('[data-testid=save]').title").await?;
        if tip != words.nothing_to_save {
            return Err(format!("{at}: the tooltip of the idle Save is {tip:?}, not {:?}", words.nothing_to_save));
        }
        let wide = drawn(a, words, false).await?;
        if let Some((d, said)) = wide.iter().zip(&words.chip).find(|(d, said)| d.words != said.text) {
            return Err(format!("{at}: the state chip says {:?} where {:?} has {:.0}px of room", d.words, said.text, d.place));
        }
        one_width(&at, &wide)?;
        one_width(&format!("{at}, in the least place"), &drawn(a, words, true).await?)?;
        placed(&at, width, a.eval(PLACED).await?)?;
        if let Some(file) = crate::env::review_shot(&format!("item-head-{}-{width}", words.tag)) {
            a.screenshot(&file).await?;
        }
    }
    Ok(())
}

/// The head in every language of the admin, each in a browser of its own, one at a time, so the main browser stays in English.
pub(super) async fn in_every_language(base: &str) -> Result<usize, String> {
    let all = languages()?;
    for words in &all {
        let a = Admin::open_in_language(base, 390, 844, &words.tag).await?;
        let done = async {
            a.goto("/admin/").await?;
            a.sign_in("admin@example.com", crate::password::demo()).await?;
            speaks(&a, words).await
        }
        .await;
        a.close().await;
        done?;
    }
    Ok(all.len())
}

// The closest tests are the ones of `form_bar_rules.rs` (limits of the same bar without a browser); that file has no room for these within
// 300 lines.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chip_that_cuts_a_text_changes_its_place_or_is_wider_than_its_words_is_a_fault() {
        let drawn = |words: &str, place: f64, pill: f64, text: f64| Drawn { words: words.into(), place, pill, text };
        let after = |d: Drawn| one_width("en", &[drawn("Saved", 160.0, 58.0, 36.0), d]);
        assert_eq!(after(drawn("99 unsaved changes", 160.4, 144.0, 122.0)), Ok(()));
        assert!(after(drawn("99 unsaved changes", 160.0, 171.0, 149.0)).unwrap_err().contains("pill of 171px"));
        assert!(after(drawn("99 unsaved changes", 160.0, 100.0, 122.0)).unwrap_err().contains("is 122px in a pill of 100px"));
        assert!(after(drawn("99 unsaved changes", 171.0, 144.0, 122.0)).unwrap_err().contains("171px with \"99 unsaved changes\""));
        assert!(after(drawn("Unsaved", 160.0, 144.0, 34.0)).unwrap_err().contains("110px of free room"));
        assert!(one_width("en", &[]).unwrap_err().contains("no text"));
    }

    #[test]
    fn a_chip_under_the_title_or_a_row_of_buttons_out_of_place_is_a_fault() {
        assert_eq!(placed("ar", 1440, [1.0, 0.0, 12.0]), Ok(()));
        assert_eq!(placed("en", 390, [0.0, 0.5, 8.0]), Ok(()), "a long title on a phone has the chip under it");
        assert_eq!(placed("ar", 768, [1.0, 400.0, 8.0]), Ok(()), "a row of its own ends after its last button");
        assert!(placed("ar", 768, [0.0, 0.0, 8.0]).unwrap_err().contains("not beside"));
        assert!(placed("en", 390, [0.0, 60.0, 8.0]).unwrap_err().contains("60px"));
        assert!(placed("en", 1101, [1.0, 60.0, 8.0]).unwrap_err().contains("60px"));
        assert!(placed("ar", 768, [1.0, 0.0, 400.0]).unwrap_err().contains("400px from Save"));
    }
}
