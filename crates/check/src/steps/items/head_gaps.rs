//! The fields of the item form beside the details panel (issue #1186), measured for the step `item-header`: every field starts under its label with
//! the same gap, the rows of the form are the same distance apart, the strip of the Body ends at the edge of the boxes above it, a box with no hint
//! stands level with its neighbour that has one, and the form keeps a readable width and its breadcrumb whole.

/// What [`Gaps`] holds, read from the page of the article form (Title and Slug in one row, Body under them).
pub(super) const GAPS: &str = "(() => { const q = s => document.querySelector(s), box = e => e.getBoundingClientRect();
  const field = n => q(`[data-testid=field-box-${n}]`), [t, s, b] = ['title', 'slug', 'body'].map(field);
  const label = f => box(f.querySelector('.label, label')), control = f => box(f.querySelector('.input, .textarea, .md-bar')),
  down = f => { const l = label(f), c = control(f); return Math.min(l.bottom, c.bottom) > Math.max(l.top, c.top) ? 0 : c.top - l.bottom; };
  const side = Math.abs(box(t).top - box(s).top) < 2, above = side ? Math.max(box(t).bottom, box(s).bottom) : box(s).bottom;
  const edge = Math.max(...['title', 'slug'].map(n => box(q(`[data-testid=field-${n}]`)).right)), strip = box(b.querySelector('.md-bar')).right;
  const crumb = q('[data-testid=breadcrumbs]');
  return JSON.stringify({ label: [t, s, b].map(down), rows: box(b.querySelector('.md-bar')).top - above,
    strip: strip - edge, boxes: side ? Math.abs(box(q('[data-testid=field-title]')).top - box(q('[data-testid=field-slug]')).top) : 0,
    side, form: box(q('.item-main')).width, crumb: crumb ? Math.max(0, ...[...crumb.children].map(c => c.scrollWidth - c.clientWidth)) : null, rowgap: parseFloat(getComputedStyle(q('.item-fields')).rowGap) }); })()";

/// The gaps and edges of the form, in pixels.
#[derive(serde::Deserialize, Clone)]
pub(super) struct Gaps {
    /// From the bottom of each label (Title, Slug, Body) to the top of its box.
    label: [f64; 3],
    /// From the field above to the Body, and the grid's own gap between rows.
    rows: f64,
    rowgap: f64,
    /// How far the Body's strip ends past the edge of Title and Slug.
    strip: f64,
    /// How far the boxes of Title and Slug stand apart in height when they share a row.
    boxes: f64,
    side: bool,
    /// The width of the writing column, and how far the most cut part of the breadcrumb is cut (nothing: the breadcrumb is missing).
    form: f64,
    crumb: Option<f64>,
}

/// The least width the writing column keeps beside the open details panel: a title of two lines, no cut breadcrumb.
const READABLE: f64 = 480.0;

/// The first fault in the gaps, or nothing.
pub(super) fn level(at: &str, g: &Gaps) -> Result<(), String> {
    // The Body's label shares the row of its tabs (no gap) or stands above them with the gap of the other labels.
    let spread = (g.label[1] - g.label[0]).abs().max(if g.label[2] < 0.5 { 0.0 } else { (g.label[2] - g.label[0]).abs() });
    let faults = [
        (spread > 1.0, format!("the labels of Title, Slug and Body stand {:.0}, {:.0} and {:.0}px above their boxes", g.label[0], g.label[1], g.label[2])),
        ((g.rows - g.rowgap).abs() > 1.5, format!("the Body is {:.0}px under the field above, the rows of the form are {:.0}px apart", g.rows, g.rowgap)),
        (g.strip.abs() > 1.0, format!("the strip of the Body ends {:.0}px past the boxes of Title and Slug", g.strip)),
        (g.side && g.boxes > 1.0, format!("the boxes of Title and Slug stand {:.0}px apart in height", g.boxes)),
        (g.form < READABLE, format!("the writing column is {:.0}px wide, under the {READABLE:.0}px a form needs", g.form)),
        (g.crumb.is_none(), "the page has no breadcrumb to measure".to_string()),
        (g.crumb.unwrap_or(0.0) > 0.5, format!("the breadcrumb is cut off by {:.0}px", g.crumb.unwrap_or(0.0))),
    ];
    first_fault(at, faults)
}

/// The first of the measured faults that is true, named with where it was measured (shared by the head checks of the item form).
pub(super) fn first_fault(at: &str, faults: impl IntoIterator<Item = (bool, String)>) -> Result<(), String> {
    match faults.into_iter().find(|(bad, _)| *bad) {
        Some((_, why)) => Err(format!("{at}: {why}")),
        None => Ok(()),
    }
}

// The closest test is `a_head_without_room_for_what_it_holds_is_a_fault` in `head_room.rs`, which has no room for these within 300 lines.
#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: Gaps = Gaps { label: [6.0; 3], rows: 24.0, rowgap: 24.0, strip: 0.0, boxes: 0.0, side: true, form: 560.0, crumb: Some(0.0) };

    #[test]
    fn a_form_out_of_line_is_a_fault() {
        assert_eq!(level("at 1100px", &GOOD), Ok(()));
        let says = |g: Gaps, why: &str| {
            let err = level("at 1100px", &g).unwrap_err();
            assert!(err.contains(why), "{err}");
        };
        says(Gaps { label: [6.0, 6.0, 40.0], ..GOOD }, "6, 6 and 40px above");
        says(Gaps { rows: 124.0, ..GOOD }, "124px under the field above");
        says(Gaps { strip: 25.0, ..GOOD }, "25px past");
        says(Gaps { boxes: 22.0, ..GOOD }, "22px apart in height");
        says(Gaps { form: 440.0, ..GOOD }, "440px wide");
        says(Gaps { crumb: Some(30.0), ..GOOD }, "cut off by 30px");
        says(Gaps { crumb: None, ..GOOD }, "no breadcrumb");
        assert_eq!(level("at 390px", &Gaps { boxes: 40.0, side: false, ..GOOD }), Ok(()));
    }
}
