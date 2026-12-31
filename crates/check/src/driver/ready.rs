//! A click only on a control that is ready for it (issue #472): there, enabled, the top thing at its middle and in the
//! same place for a few frames in a row. A click sent while a panel still opens or the page still draws lands beside the
//! button, and then nothing happens and no message shows.

use super::Admin;
use chromiumoxide::layout::Point;

/// How many reads in a row, one frame apart, must find the control in the same place.
pub const STILL_READS: usize = 3;

/// Where the middle of the control is once the last [`STILL_READS`] reads found it ready in the same place, or why it is
/// not ready yet. A read is `at x y width height`, or a few words that say what is wrong (`not there`, `disabled`,
/// `covered by …`).
pub fn ready_point(reads: &[String]) -> Result<Point, String> {
    let Some(last) = reads.last() else {
        return Err(MOVES.into());
    };
    let Some([x, y, w, h]) = place(last) else {
        return Err(last.clone());
    };
    let still =
        reads.len() >= STILL_READS && reads[reads.len() - STILL_READS..].iter().all(|r| r == last);
    if !still {
        return Err(MOVES.into());
    }
    Ok(Point::new(x + w / 2.0, y + h / 2.0))
}

/// What [`ready_point`] says about a control that was not in the same place long enough.
const MOVES: &str = "it still moves";

/// The four numbers of an `at x y width height` read.
fn place(read: &str) -> Option<[f64; 4]> {
    let numbers: Vec<f64> = read
        .strip_prefix("at ")?
        .split(' ')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    numbers.try_into().ok()
}

/// Reads the control: scrolls it into view and answers its place, or what keeps it from taking a click.
fn look(selector: &str) -> String {
    format!(
        "(() => {{ const el = document.querySelector({selector:?}); if (!el) return 'not there'; \
         if (el.matches(':disabled') || el.getAttribute('aria-disabled') === 'true') return 'disabled'; \
         el.scrollIntoView({{ block: 'nearest', inline: 'nearest', behavior: 'instant' }}); \
         const r = el.getBoundingClientRect(); if (r.width < 1 || r.height < 1) return 'not shown'; \
         const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); \
         if (!top || !el.contains(top)) return 'covered by ' + (top ? top.tagName.toLowerCase() + (top.dataset.testid ? '[' + top.dataset.testid + ']' : '') : 'nothing'); \
         return 'at ' + [r.x, r.y, r.width, r.height].map(v => Math.round(v * 10) / 10).join(' '); }})()"
    )
}

impl Admin {
    /// Click `selector` once it is ready (see [`ready_point`]), reading it once per frame for at most
    /// [`super::steady::STEADY_LIMIT`]. When it never gets ready the error says why, so the report names a disabled,
    /// covered or moving control instead of a message that never came.
    pub async fn click_ready(&self, selector: &str) -> Result<(), String> {
        self.wait(selector).await?;
        let start = std::time::Instant::now();
        let mut reads: Vec<String> = Vec::new();
        let point = loop {
            self.frames(1).await?;
            reads.push(self.eval::<String>(&look(selector)).await?);
            if reads.len() > STILL_READS {
                reads.remove(0);
            }
            match ready_point(&reads) {
                Ok(p) => break p,
                Err(why) if start.elapsed() >= super::steady::STEADY_LIMIT => {
                    return Err(format!("{selector} was not ready for a click: {why}"));
                }
                Err(_) => {}
            }
        };
        self.click_at(point, selector).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reads(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    // Closest existing test: `steady::tests::read_steady_waits_for_two_equal_reads`; `steady` takes any two equal reads,
    // also two equal "disabled" ones, and gives no place to click, so it cannot be extended to say when a control is ready.
    #[test]
    fn three_reads_in_the_same_place_give_the_middle_of_the_control() {
        let got = ready_point(&reads(&[
            "at 1 2 3 4",
            "at 10 20 30 40",
            "at 10 20 30 40",
            "at 10 20 30 40",
        ]));
        assert_eq!(got.map(|p| (p.x, p.y)), Ok((25.0, 40.0)));
    }

    #[test]
    fn a_control_that_still_moves_or_was_read_too_few_times_is_not_ready() {
        let moving = ready_point(&reads(&[
            "at 10 20 30 40",
            "at 12 20 30 40",
            "at 10 20 30 40",
        ]));
        assert_eq!(moving.err(), Some("it still moves".to_string()));
        let few = ready_point(&reads(&["at 10 20 30 40", "at 10 20 30 40"]));
        assert_eq!(few.err(), Some("it still moves".to_string()));
        assert_eq!(ready_point(&[]).err(), Some("it still moves".to_string()));
    }

    #[test]
    fn a_missing_disabled_or_covered_control_says_why() {
        for why in ["not there", "disabled", "covered by div.toast"] {
            let got = ready_point(&reads(&["at 10 20 30 40", "at 10 20 30 40", why]));
            assert_eq!(got.err(), Some(why.to_string()));
        }
        let odd = ready_point(&reads(&["at 1 2", "at 1 2", "at 1 2"]));
        assert_eq!(odd.err(), Some("at 1 2".to_string()));
    }
}
