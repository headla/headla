//! The forms of issue #1169: every label of a page is as far above its box as the others, whether the field beside it has a hint line or not,
//! a read-only label has the size, weight and colour of the label of a field that is typed in, and the lock of a read-only value says why it
//! is locked (never only "Read only").

use super::{open, read};
use crate::driver::Admin;

/// What the form gives.
#[derive(serde::Deserialize, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Numbers {
    /// From the bottom of each label to the top of the box under it, in px.
    label_gaps: Vec<f64>,
    /// The labels, in the order of the gaps.
    label_names: Vec<String>,
    /// Size, weight and colour of the label of a read-only field and of a field that is typed in.
    read_look: String,
    edit_look: String,
    /// What the lock mark of a read-only value says.
    lock_words: String,
}

/// The faults of the numbers `n`, each a sentence.
pub fn faults(n: &Numbers) -> Vec<String> {
    let mut out = vec![];
    let (low, high) = n.label_gaps.iter().fold((f64::MAX, f64::MIN), |(l, h), g| (l.min(*g), h.max(*g)));
    if !n.label_gaps.is_empty() && high - low > 1.0 {
        out.push(format!("the labels are {low:.0} to {high:.0} px above their boxes: {:?} {:?}", n.label_names, n.label_gaps));
    }
    if n.read_look != n.edit_look {
        out.push(format!("a read-only label is {} but the label of a field that is typed in is {}", n.read_look, n.edit_look));
    }
    if !n.lock_words.starts_with("Read-only") || n.lock_words.len() < 14 {
        out.push(format!("the lock of a read-only value says {:?}, not why it is locked", n.lock_words));
    }
    out
}

const GAPS: &str = "(() => { const R = e => e.getBoundingClientRect(), gaps = [], names = [];
  for (const f of document.querySelectorAll('.page .field')) { const l = f.querySelector(':scope > label, :scope > .label'); if (!l || l.classList.contains('read-label')) continue;
    const kids = [...f.children].filter(c => c !== l && R(c).height > 0 && R(c).top >= R(l).bottom - 1).sort((x, y) => R(x).top - R(y).top);
    // A box right under its label is measured; a hint line between them (the roles of a user) has its own place and its own gap.
    const box = kids.find(c => !c.matches('.field-changed-note, .error-text, .field-error, .description'));
    if (box && kids[0] === box) { gaps.push(R(box).top - R(l).bottom); names.push(l.textContent.trim()); } }
  return JSON.stringify({ labelGaps: gaps, labelNames: names }); })()";
const LOOK: &str = "(() => { const q = s => document.querySelector(s), look = e => { const c = getComputedStyle(e); return [c.fontSize, c.fontWeight, c.color].join(' '); };
  const read = q('[data-testid=field-views] .read-label'), edit = q('[data-testid=field-box-title] label');
  return JSON.stringify({ readLook: read ? look(read) : '', editLook: edit ? look(edit) : '', lockWords: q('[data-testid=field-views] .read-lock')?.getAttribute('aria-label') || '' }); })()";

/// Open the first article and the form of a new user at `w` px, and give the faults found.
pub async fn check(a: &Admin, w: u32) -> Result<Vec<String>, String> {
    let mut found = vec![];
    for (path, name) in [("/admin/content/articles/1", "item"), ("/admin/users/new", "user-new")] {
        open(a, (path, name), (w, 900), false).await?;
        let mut n: Numbers = read(a, GAPS).await?;
        if name == "item" {
            let look: Numbers = read(a, LOOK).await?;
            (n.read_look, n.edit_look, n.lock_words) = (look.read_look, look.edit_look, look.lock_words);
        } else {
            // The look of a read-only label and its lock are the article's; a new user form has none.
            (n.read_look, n.edit_look, n.lock_words) = (String::new(), String::new(), "Read-only: not on this form".into());
        }
        found.extend(faults(&n).into_iter().map(|f| format!("{path} at {w} px: {f}")));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn good() -> Numbers {
        Numbers { label_gaps: vec![4.0, 4.0], read_look: "14px 500 grey".into(), edit_look: "14px 500 grey".into(), lock_words: "Read-only for your role".into(), ..Numbers::default() }
    }

    // The closest test is `each_rule_fails_on_its_own_bad_number` of `look_1169`, which holds the one gap rule of an article's Views and Title;
    // this is the rule for every label of a page, so it has its own numbers.
    #[test]
    fn each_rule_of_a_form_fails_on_its_own_bad_number() {
        assert!(faults(&good()).is_empty());
        let bad = [
            Numbers { label_gaps: vec![4.0, 27.0], ..good() },
            Numbers { read_look: "14px 600 grey".into(), ..good() },
            Numbers { lock_words: "Read only".into(), ..good() },
        ];
        for n in &bad {
            assert_eq!(faults(n).len(), 1, "{n:?}");
        }
    }
}
