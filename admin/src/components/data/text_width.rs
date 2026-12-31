//! The width of the words of a column (issue #1033), the one rule for every column sized by its text: a badge (`status.rs`), a date
//! (`date_width.rs`), a heading and a name. The browser measures the words in the font of the page, so a letter of any script takes the room
//! it really takes. Outside the browser (unit tests) there is no font, and a letter counts as the widest it is on average.

use crate::platform::text;
use dioxus::core::Runtime;
use dioxus::prelude::{use_hook, GlobalSignal, ReadableExt, Signal, WritableExt};

/// Pixels one Latin letter takes at most on average, at the 12 px semibold of a badge.
pub const CHAR_PX: f64 = 7.4;
/// The same for a text with letters of another script: Arabic at 13 px semibold (issue #268) is wider than Latin.
pub const CHAR_PX_WIDE: f64 = 9.0;

/// How a kind of text is drawn: its weight, its size in pixels and its digits (`font-variant-numeric`), as the style sheets set them.
#[derive(Clone, Copy)]
pub struct Face(u32, f64, &'static str);

/// Digits as wide as each needs: what words have in a table (`.dt-cell`).
const WORDS: &str = "normal";

/// A date or a number in a cell (`.dt-cell .num`): every digit has the same width.
pub const DATE: Face = Face(400, 14.0, "tabular-nums");
/// Words in a cell (`.dt-grid`).
const PLAIN: Face = Face(400, 14.0, WORDS);
/// The name of a row, a little bolder than the other cells.
pub const NAME: Face = Face(500, 14.0, WORDS);
/// A heading (`.dt-th`).
const HEADING: Face = Face(700, 13.0, WORDS);
/// A badge, at the 13 px it has in Arabic (`typography.css`): in English, at 12 px, that leaves it a few pixels to spare.
pub const BADGE: Face = Face(600, 13.0, WORDS);

/// The padding of a cell: 12 px at each side.
pub const CELL_PADDING: f64 = 12.0 + 12.0;
/// What a sortable heading has beside its words: the padding (12 px and 8 px), the arrows (12 px) and the menu button (24 px), each 4 px after
/// what is before it.
const HEADING_CHROME: f64 = 12.0 + 8.0 + 4.0 + 12.0 + 4.0 + 24.0;

/// A label of a phone's card (`data-table.css`).
const CARD_LABEL: Face = Face(400, 13.0, WORDS);
/// The most room the labels of a phone's card take from their values; a longer label wraps.
const CARD_LABEL_MOST: f64 = 88.0;
/// The room kept after the longest label, so it never touches its value (issue #1519).
const CARD_LABEL_GAP: f64 = 8.0;

/// Counts the times fonts arrived. What measured a text is drawn again then, with the width the text has in its own font.
static FONTS: GlobalSignal<u32> = Signal::global(|| 0);

/// Watch the fonts of the page arrive: the root component calls it once.
pub fn use_font_watch() {
    use_hook(|| {
        let fonts = FONTS.signal();
        text::on_fonts_loaded(move || fonts_arrived(fonts));
    });
}

fn fonts_arrived(mut fonts: Signal<u32>) {
    *fonts.write() += 1;
}

/// Make the component being drawn (or the effect being run) depend on the fonts; nothing to do outside a running screen, in a unit test.
pub fn follow_fonts() {
    if Runtime::try_current().is_some() {
        let _ = FONTS.read();
    }
}

/// The width in pixels of the widest of `texts`, 0 for none. The component that asks is drawn again when a font arrives.
pub fn widest(texts: &[String], Face(weight, size, figures): Face) -> f64 {
    follow_fonts();
    text::widest(texts, weight, size, figures)
        .unwrap_or_else(|| texts.iter().map(|t| estimate(t)).fold(0.0_f64, f64::max))
}

/// The width of `text` by its number of letters.
fn estimate(text: &str) -> f64 {
    let px = if text.is_ascii() {
        CHAR_PX
    } else {
        CHAR_PX_WIDE
    };
    text.chars().count() as f64 * px
}

/// The width a column needs for its sortable heading `label`, never cut.
pub fn heading_width(label: &str) -> u32 {
    (widest(&[label.to_string()], HEADING) + HEADING_CHROME).ceil() as u32
}

/// The width a column of names needs for its heading `label` and the longest of `names`, never cut.
pub fn name_width(label: &str, names: &[String]) -> u32 {
    column_width(label, names, NAME)
}

/// The width a column of plain words needs for its heading `label` and the longest of `texts`, never cut.
pub fn words_width(label: &str, texts: &[String]) -> u32 {
    column_width(label, texts, PLAIN)
}

fn column_width(label: &str, texts: &[String], face: Face) -> u32 {
    let longest = (widest(texts, face) + CELL_PADDING).ceil() as u32;
    longest.max(heading_width(label))
}

/// The width of the labels of a phone's card: as wide as the widest, so the values beside them get the rest.
pub fn card_label_width(labels: &[String]) -> u32 {
    (widest(labels, CARD_LABEL).min(CARD_LABEL_MOST) + CARD_LABEL_GAP).ceil() as u32
}

#[cfg(test)]
#[path = "text_width_tests.rs"]
mod tests;
