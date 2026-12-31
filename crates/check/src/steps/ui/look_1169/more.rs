//! The rest of issue #1169: the "Add a tag" box is as high as the other boxes of the form (the components page), and the pages in Arabic:
//! a crumb of the breadcrumb is isolated from its neighbours (a Latin name in an Arabic line). Issue #1324: a value inside a translated sentence
//! is isolated and the sentence keeps its order, and the demo's "Site settings" has a name in Arabic.

use super::{open, read};
use crate::driver::Admin;

/// What the pages give.
#[derive(serde::Deserialize, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Numbers {
    /// Height of the box of the tags and of a text box, in px.
    tags_height: f64,
    box_height: f64,
    /// `unicode-bidi` of each crumb, and the first crumb's right edge minus the last one's (right to left: positive).
    crumb_bidi: Vec<String>,
    crumb_order: f64,
}

/// The faults of the numbers `n` in language `tag` (`en` for the components page), each a sentence.
pub fn faults(n: &Numbers, tag: &str) -> Vec<String> {
    let mut out = vec![];
    if tag == "en" && (n.tags_height == 0.0 || (n.tags_height - n.box_height).abs() > 1.0) {
        out.push(format!("the tags box is {:.0} px high, a text box {:.0} px", n.tags_height, n.box_height));
    }
    if tag == "ar" {
        if n.crumb_bidi.iter().any(|b| !b.contains("isolate")) {
            out.push(format!("the crumbs of the breadcrumb are not isolated: {:?}", n.crumb_bidi));
        }
        if n.crumb_order <= 0.0 {
            out.push("the breadcrumb does not run from the right".into());
        }
    }
    out
}

/// The smallest width, in px, of the place of the state chip in Arabic in a head of 32 to 36 rem (issue #1324): the short word needs
/// 5.5 rem; English needs 4.375 rem (`action-bar.css`).
const CHIP_PLACE: f64 = 88.0;

/// The fault of the width `width` of the state chip's place in Arabic, if any.
pub fn chip_fault(width: f64) -> Option<String> {
    (width + 0.5 < CHIP_PLACE).then(|| format!("the place of the state chip is {width:.0} px wide in ar (at least {CHIP_PLACE:.0}): its short word is cut"))
}

const CHIP: &str = "(() => { const s = document.querySelector('.page-head.sticky .save-state.fits'); return JSON.stringify(s ? s.getBoundingClientRect().width : 0); })()";

/// The first article at 1200 px with the right panel open (a head of about 536 px) in Arabic: the chip keeps the place its short word needs.
/// The closest test is `item_panel::check` (the same page and width, in English); it cannot be extended, because it runs in the one language.
pub async fn chip_place(a: &Admin) -> Result<Vec<String>, String> {
    crate::steps::ui::typography::pick(a, "ar").await?;
    open(a, ("/admin/content/articles/1", "item-panel-ar"), (1200, 900), true).await?;
    let width: f64 = read(a, CHIP).await?;
    let fault = chip_fault(width).map(|f| format!("item page in ar at 1200 px with the panel open: {f}"));
    Ok(fault.into_iter().collect())
}

/// What the sentences with a value give.
#[derive(serde::Deserialize, Default, Debug)]
#[serde(default)]
pub struct Sentences {
    /// How many sentences with an isolated value were measured.
    n: usize,
    /// The sentences whose parts do not stand in reading order, with their words.
    broken: Vec<String>,
    /// The crumbs of the breadcrumb of the page.
    crumbs: Vec<String>,
}

/// The faults of the sentences and crumbs in Arabic: a sentence with a value in the other direction (the collection's name in "Edit article")
/// has the value isolated and its parts in reading order, and the name of the demo's single collection is not the English one.
pub fn sentence_faults(s: &Sentences, single: bool) -> Vec<String> {
    let mut out = vec![];
    if s.n == 0 {
        out.push("no sentence with an isolated value was found: a value is not set apart from the words around it".into());
    }
    if !s.broken.is_empty() {
        out.push(format!("a sentence does not keep its order around its value: {:?}", s.broken));
    }
    if single && (s.crumbs.is_empty() || s.crumbs.iter().any(|c| c.contains("Site settings"))) {
        out.push(format!("the collection in the breadcrumb of ar is not named in ar: {:?}", s.crumbs));
    }
    out
}

/// Every sentence of the page that holds an isolated value (U+2068 ... U+2069): the character before and the one after, on the same line, stand
/// on the reading side of the value (right of it in Arabic, left of it in a language that runs from the left), and the crumbs.
const SENTENCES: &str = r#"(() => { const out = { n: 0, broken: [], crumbs: [...document.querySelectorAll('[data-testid=breadcrumbs] > a')].map(a => a.textContent.trim()) };
  const rtl = getComputedStyle(document.body).direction === 'rtl', w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  const box = (n, i) => { const r = document.createRange(); r.setStart(n, i); r.setEnd(n, i + 1); return r.getBoundingClientRect(); };
  for (let n; (n = w.nextNode());) { const t = n.nodeValue, s = t.indexOf('\u2068'), e = t.indexOf('\u2069', s);
    if (s < 0 || e < s + 2 || !n.parentElement.offsetParent) continue;
    let p = s - 1, q = e + 1; while (p >= 0 && /\s/.test(t[p])) p--; while (q < t.length && /\s/.test(t[q])) q++;
    const first = box(n, s + 1), last = box(n, e - 1), same = b => b.width > 0 && Math.abs(b.top - first.top) < first.height / 2; let did = false;
    if (p >= 0) { const b = box(n, p); if (same(b)) { did = true; if (!(rtl ? b.left >= last.right - 1 : b.right <= first.left + 1)) out.broken.push(t.slice(Math.max(0, s - 8), e + 1)); } }
    if (q < t.length) { const b = box(n, q); if (same(b)) { did = true; if (!(rtl ? b.right <= first.left + 1 : b.left >= last.right - 1)) out.broken.push(t.slice(s, Math.min(t.length, q + 8))); } }
    if (did) out.n++; }
  return JSON.stringify(out); })()"#;

const TAGS: &str = "(() => { const R = e => e.getBoundingClientRect(), t = document.querySelector('.tags-box'), b = [...document.querySelectorAll('.field-box')].find(x => !x.matches('.tags-box, .multi-box') && x.querySelector('input[type=text]'));
  return JSON.stringify({ tagsHeight: t ? R(t).height : 0, boxHeight: b ? R(b).height : 0 }); })()";
const HEAD: &str = "(() => { const c = [...document.querySelectorAll('[data-testid=breadcrumbs] > a, [data-testid=breadcrumbs] > .current')], R = e => e.getBoundingClientRect();
  return JSON.stringify({ crumbBidi: c.map(e => getComputedStyle(e).unicodeBidi), crumbOrder: R(c[0]).right - R(c[c.length - 1]).right }); })()";

/// The components page, then the first article in Arabic, with a picture of each. The page stays in Arabic: the
/// step brings it back to English when it ends.
pub async fn check(a: &Admin, w: u32) -> Result<Vec<String>, String> {
    let mut found = vec![];
    open(a, ("/admin/components", "components"), (w, 900), false).await?;
    let n: Numbers = read(a, TAGS).await?;
    found.extend(faults(&n, "en").into_iter().map(|f| format!("components at {w} px: {f}")));
    crate::steps::ui::typography::pick(a, "ar").await?;
    open(a, ("/admin/content/articles/1", "item-ar"), (w, 900), false).await?;
    let n: Numbers = read(a, HEAD).await?;
    let s: Sentences = read(a, SENTENCES).await?;
    let item = faults(&n, "ar").into_iter().chain(sentence_faults(&s, false));
    found.extend(item.map(|f| format!("item page in ar at {w} px: {f}")));
    open(a, ("/admin/content/site_settings", "single-ar"), (w, 900), false).await?;
    let s: Sentences = read(a, SENTENCES).await?;
    found.extend(sentence_faults(&s, true).into_iter().filter(|f| f.starts_with("the collection")).map(|f| format!("site settings in ar at {w} px: {f}")));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `each_rule_fails_on_its_own_bad_number` of `look_1169`; these rules read the components page and the pages in
    // Arabic, so they have their own numbers.
    #[test]
    fn each_rule_of_the_languages_and_the_tags_fails_on_its_own_bad_number() {
        let good = Numbers { tags_height: 36.0, box_height: 36.0, crumb_bidi: vec!["isolate".into()], crumb_order: 80.0 };
        assert!(["ar", "en"].iter().all(|t| faults(&good, t).is_empty()));
        let bad = [
            ("en", Numbers { tags_height: 48.0, box_height: 36.0, ..Numbers::default() }),
            ("en", Numbers { tags_height: 0.0, box_height: 36.0, ..Numbers::default() }),
            ("ar", Numbers { crumb_bidi: vec!["normal".into()], crumb_order: 80.0, ..Numbers::default() }),
            ("ar", Numbers { crumb_bidi: vec!["isolate".into()], crumb_order: -80.0, ..Numbers::default() }),
        ];
        for (tag, n) in &bad {
            assert_eq!(faults(n, tag).len(), 1, "{tag}: {n:?}");
        }
    }

    // The closest test is the one above; the sentence rules read other numbers (a sentence and the crumbs), so they have their own.
    #[test]
    fn each_rule_of_the_sentences_fails_on_its_own_bad_number() {
        let good = Sentences { n: 2, broken: vec![], crumbs: vec!["Content".into(), "\u{2068}\u{625}\u{639}\u{62f}\u{627}\u{62f}\u{2069}".into()] };
        assert!(sentence_faults(&good, true).is_empty());
        let bad = [
            Sentences { n: 0, ..Sentences::default() },
            Sentences { n: 1, broken: vec!["x article".into()], ..Sentences::default() },
            Sentences { n: 1, crumbs: vec!["Content".into(), "Site settings".into()], ..Sentences::default() },
            Sentences { n: 1, crumbs: vec![], ..Sentences::default() },
        ];
        // The first two are no single page: only the sentence rules apply to them.
        for (i, n) in bad.iter().enumerate() {
            assert_eq!(sentence_faults(n, i >= 2).len(), 1, "{n:?}");
        }
    }

    // The closest test is the first one of this module (a rule fails on its own bad number); the chip's place is one number with a limit of its own.
    #[test]
    fn a_chip_place_narrower_than_its_short_word_fails_in_arabic() {
        assert!(chip_fault(70.0).is_some());
        assert!(chip_fault(88.0).is_none());
    }
}
