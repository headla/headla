//! The places of a screenshot that show something made fresh on every run. Next to every picture a
//! `<name>.mask.json` is written: a list of `[x, y, width, height]` rectangles in picture pixels.
//! `headla-check --compare` leaves those places out, because a time or an id differs between two runs
//! without the page having changed. A place counts when its own text holds an ISO date, a clock time
//! (`14:05`), a month written out with a day, a distance such as "just now" or "3 hours ago", or an id
//! (a UUID), or when its tooltip holds an ISO date. A server address on this machine with its port (`127.0.0.1:41234`:
//! the self-test's server takes a free port on every run, issue #174) masks the whole line it is set in, since the text
//! after a port of other digits moves.

use crate::compare::{mask_path, Rect};
use crate::driver::Admin;
use std::path::Path;

/// Script for the page: the rectangles as JSON text. Rectangles are padded by one pixel.
const FIND: &str = r#"(() => {
  const month = '(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\\.?';
  const iso = /\d{4}-\d{2}-\d{2}/;
  const time = [
    iso,
    /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/i,
    /\b\d{1,2}:\d{2}\b/,
    /^(just now|(in )?\d+ (second|minute|hour|day|month|year)s?( ago)?)$/i,
    new RegExp('\\b' + month + ' \\d{1,2}\\b|\\b\\d{1,2} ' + month + ' \\d{4}\\b', 'i'),
  ];
  // A server address with its port: the digits are of different widths, so the text after the port moves too, and the
  // whole line it is set in is masked (its nearest element that is not inline).
  const address = /\b(localhost|127\.0\.0\.1):\d{2,5}\b/;
  const line = el => { while (el.parentElement && getComputedStyle(el).display === 'inline') el = el.parentElement; return el; };
  const scale = window.devicePixelRatio || 1;
  const found = [];
  for (const el of document.body.querySelectorAll('*')) {
    const own = (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA')
      ? el.value
      : Array.from(el.childNodes).filter(n => n.nodeType === 3).map(n => n.textContent).join('');
    const text = (own || '').trim();
    const title = el.getAttribute('title') || '';
    const moves = address.test(text);
    if (!moves && !time.some(r => r.test(text)) && !iso.test(title)) continue;
    const r = (moves ? line(el) : el).getBoundingClientRect();
    if (r.width > 0 && r.height > 0) {
      found.push([r.x * scale - 1, r.y * scale - 1, r.width * scale + 2, r.height * scale + 2].map(Math.round));
    }
  }
  return JSON.stringify(found);
})()"#;

/// Find the places of the current page that show the time and write them next to `picture`.
pub async fn save(page: &Admin, picture: &Path) -> Result<(), String> {
    let json = page.eval::<String>(FIND).await?;
    std::fs::write(mask_path(picture), json).map_err(|e| e.to_string())
}

/// The rectangles, in picture pixels, of the elements under `selector` (itself included) whose text shows a port
/// (`:41234`), the boxes the address is set in as well as the words of it: the same measure as [`FIND`].
fn places(selector: &str) -> String {
    format!(
        "JSON.stringify([...document.querySelectorAll({selector:?})].flatMap(e => [e, ...e.querySelectorAll('*')]) \
         .filter(e => /:\\d{{2,5}}\\b/.test(e.textContent)) \
         .map(e => {{ const r = e.getBoundingClientRect(), s = window.devicePixelRatio || 1; \
         return [r.x * s, r.y * s, r.width * s, r.height * s]; }}))"
    )
}

/// Is `place` whole inside one of `masks`?
fn covered(place: &Rect, masks: &[Rect]) -> bool {
    let [x, y, w, h] = *place;
    masks
        .iter()
        .any(|m| x >= m[0] && y >= m[1] && x + w <= m[0] + m[2] && y + h <= m[1] + m[3])
}

/// How many of the places that show a server's port under `selector` are not covered whole by a rectangle written next to `picture` (issue #174),
/// and how many it found: a step proves that what is made fresh on every run is left out of the comparison.
pub async fn uncovered(
    page: &Admin,
    picture: &Path,
    selector: &str,
) -> Result<(usize, usize), String> {
    let text = std::fs::read_to_string(mask_path(picture)).map_err(|e| e.to_string())?;
    let masks: Vec<Rect> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let found: Vec<Rect> = serde_json::from_str(&page.eval::<String>(&places(selector)).await?)
        .map_err(|e| e.to_string())?;
    Ok((
        found.iter().filter(|p| !covered(p, &masks)).count(),
        found.len(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `compare_tests::one_changed_pixel_is_found_and_a_masked_one_is_not`, which asks whether one pixel is
    // inside a mask; this asks whether a whole element is, which that folder test cannot express.
    #[test]
    fn a_place_counts_as_covered_only_when_one_mask_holds_all_of_it() {
        let masks = [[10.0, 10.0, 100.0, 20.0], [200.0, 0.0, 10.0, 10.0]];
        assert!(covered(&[10.0, 10.0, 100.0, 20.0], &masks));
        assert!(covered(&[20.0, 15.0, 30.0, 5.0], &masks));
        assert!(
            !covered(&[20.0, 15.0, 100.0, 5.0], &masks),
            "it reaches out of the mask"
        );
        assert!(
            !covered(&[9.0, 10.0, 10.0, 10.0], &masks),
            "it starts before the mask"
        );
        assert!(
            !covered(&[0.0, 40.0, 5.0, 5.0], &[]),
            "no mask covers nothing"
        );
    }
}
