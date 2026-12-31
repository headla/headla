//! The measuring of a form page (issue #495): one JavaScript function that takes the page frame (`.page[data-kind]`) and answers with the
//! faults a person would see, each starting with its rule:
//!
//! * `column`: the page is no wider than its kind allows (the readable column of a form page, plus the rail of details for the item page);
//! * `inputs`: no input, text area or select is wider than the form column;
//! * `rows`: two fields side by side have their boxes start at the same height (1.5 px of difference is allowed);
//! * `rail`: the rail of details stands beside the writing column from 1200 px and under it below, and the writing column is no wider than
//!   the form column.
//!
//! A test page with a fault of each rule has to fail and a clean one has to pass (`proof`), so the check cannot pass whatever a page looks like.

use crate::driver::Admin;

/// The rules, as the faults start.
pub const RULES: [&str; 4] = ["column", "inputs", "rows", "rail"];

/// The function: `(page) => [faults]`.
pub const AUDIT: &str = r#"((page) => {
  const out = [];
  const root = getComputedStyle(document.documentElement);
  const token = (name) => { const p = document.createElement('div'); p.style.cssText = 'position:absolute;visibility:hidden;width:var(' + name + ')'; document.body.appendChild(p); const w = p.getBoundingClientRect().width; p.remove(); return w; };
  const form = token('--form-width'), rail = token('--form-rail'), gap = token('--form-gap');
  const live = (el) => { const r = el.getBoundingClientRect(); return r.width > 1 && r.height > 1 && getComputedStyle(el).visibility === 'visible'; };
  const label = (el) => (el.getAttribute('data-testid') || el.tagName.toLowerCase() + '.' + String(el.className).trim().split(/\s+/)[0]);
  const kind = page.getAttribute('data-kind');
  const limit = kind === 'form' ? form : kind === 'form-rail' ? form + gap + rail : Infinity;
  const width = page.getBoundingClientRect().width;
  if (width > limit + 1) out.push('column: the ' + kind + ' page is ' + Math.round(width) + ' px wide, wider than the ' + Math.round(limit) + ' px of its kind');
  for (const el of page.querySelectorAll('input:not([type=checkbox]):not([type=radio]):not([type=hidden]), textarea, select')) {
    const w = el.getBoundingClientRect().width;
    if (live(el) && w > form + 1) out.push('inputs: ' + label(el) + ' is ' + Math.round(w) + ' px wide, wider than the ' + Math.round(form) + ' px form column');
  }
  const control = (f) => [...f.querySelectorAll('input:not([type=hidden]), textarea, select, button.switch, [role=combobox], .select-box')].find(live);
  for (const grid of page.querySelectorAll('.grid-2, .item-fields')) {
    const kids = [...grid.children].filter(live);
    for (let i = 0; i < kids.length; i++) for (let j = i + 1; j < kids.length; j++) {
      const a = kids[i].getBoundingClientRect(), b = kids[j].getBoundingClientRect();
      if (Math.abs(a.top - b.top) > 3 || Math.abs(a.left - b.left) < 20) continue;
      const ca = control(kids[i]), cb = control(kids[j]);
      if (!ca || !cb) continue;
      const d = Math.abs(ca.getBoundingClientRect().top - cb.getBoundingClientRect().top);
      if (d > 1.5) out.push('rows: ' + label(kids[i]) + ' and ' + label(kids[j]) + ' stand side by side, but their boxes start ' + d.toFixed(1) + ' px apart');
    }
  }
  const main = page.querySelector('.item-main'), details = page.querySelector('.item-details');
  if (main) {
    const m = main.getBoundingClientRect();
    if (m.width > form + 1) out.push('rail: the writing column is ' + Math.round(m.width) + ' px wide, wider than the ' + Math.round(form) + ' px form column');
    if (details) {
      const d = details.getBoundingClientRect();
      const beside = d.left >= m.right - 1 && Math.abs(d.top - m.top) <= 2, under = d.top >= m.bottom - 1;
      if (innerWidth >= 1200 && !beside) out.push('rail: at ' + innerWidth + ' px the details are not beside the writing column');
      if (innerWidth < 1200 && !under) out.push('rail: at ' + innerWidth + ' px the details are not under the writing column');
    } else {
      // With no details the page is one column: its bar ends where the writing column ends (review of issue #109).
      const head = page.querySelector('.page-head.sticky');
      if (head && Math.abs(head.getBoundingClientRect().right - m.right) > 2) out.push('rail: the bar ends at ' + Math.round(head.getBoundingClientRect().right) + ' px, the writing column at ' + Math.round(m.right) + ' px, with no details beside it');
    }
  }
  return out;
})"#;

/// A page with one fault of each rule, and a page that is right. The frame of the faulty one is widened inline, as no style sheet would, past the widest form column (1120 px on a very wide window, issue #1040).
const FAULTY: &str = r##"
<div id="fp-faulty" class="page" data-kind="form" style="max-width:none;width:1500px;font:14px sans-serif">
  <div class="grid-2" style="display:grid;grid-template-columns:1fr 1fr;gap:16px">
    <div class="field" style="align-self:start"><label>One</label><input class="input" style="width:1400px;height:30px"></div>
    <div class="field" style="align-self:start"><label>Two</label><input class="input" style="width:100px;height:30px;margin-top:22px"></div>
  </div>
  <div class="item-main" style="width:1300px;height:20px"></div><div class="item-details" style="width:100px;height:20px"></div>
</div>"##;

const CLEAN: &str = r##"
<div id="fp-clean" class="page" data-kind="form" style="max-width:600px;font:14px sans-serif">
  <div class="grid-2" style="display:grid;grid-template-columns:1fr 1fr;gap:16px">
    <div class="field"><label>One</label><input class="input" style="width:200px;height:30px"></div>
    <div class="field"><label>Two</label><input class="input" style="width:200px;height:30px"></div>
  </div>
</div>"##;

/// Measure a test page: it is put in the document, its frame measured and the page taken out again, in one call.
async fn measure(a: &Admin, html: &str, id: &str) -> Result<Vec<String>, String> {
    a.eval(&format!(
        "(() => {{ document.body.insertAdjacentHTML('beforeend', {html:?}); const page = document.getElementById({id:?}); \
         try {{ return {AUDIT}(page); }} finally {{ page.remove(); }} }})()"
    ))
    .await
}

/// Check the measuring on the test pages: each rule finds its fault, and the clean page has none.
pub(super) async fn proof(a: &Admin) -> Result<String, String> {
    let faulty = measure(a, FAULTY, "fp-faulty").await?;
    let missed: Vec<&str> = RULES
        .into_iter()
        .filter(|r| !faulty.iter().any(|f| f.starts_with(&format!("{r}: "))))
        .collect();
    if !missed.is_empty() {
        return Err(format!("the form page check missed the rules {missed:?} on its test page: {faulty:?}"));
    }
    let clean = measure(a, CLEAN, "fp-clean").await?;
    if !clean.is_empty() {
        return Err(format!("the form page check found faults on the clean page of its test: {clean:?}"));
    }
    Ok(format!("its test page fails with every rule ({}) and its clean page has no fault", RULES.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `faults::fixture::tests::the_test_page_has_a_fault_for_each_rule_and_the_clean_block_has_none_of_them`; it
    // cannot be extended, because it names the rules of the layout check, and these are the rules of the form pages (issue #495).
    #[test]
    fn the_test_page_has_a_fault_for_each_rule_and_the_clean_page_has_none() {
        for rule in RULES {
            assert!(AUDIT.contains(&format!("'{rule}: ")), "the audit never says {rule}");
        }
        assert!(FAULTY.contains("width:1500px") && FAULTY.contains("margin-top:22px") && FAULTY.contains("width:1400px"));
        assert!(!CLEAN.contains("margin-top") && !CLEAN.contains("item-main"));
    }
}
