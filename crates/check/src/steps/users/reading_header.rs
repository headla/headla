//! The bar at the top at the largest text size (issue #1305): at every window width the admin supports, and in both directions of
//! writing, at the large and the largest size, with a short and a very long name, every button of the bar lies inside the window, none lies over another, no word of one is cut off, each has a name, and
//! neither the bar nor the page scrolls sideways. At 1200 px "Sign out" had been cut to "Sign ou".
//! The closest tests are `head_room.rs` (the head of the item page: the same kind of measure and verdict, with its unit tests) and the
//! step `reading` that calls this (it already sets the largest size); neither can hold these rules within 300 lines.

use crate::driver::Admin;
use std::future::Future;

/// The windows the admin supports, from a wide screen to a phone.
/// It holds the width just above each give-way point of `reading-header.css` and of the bar's rules in `shell.css` and `reading.css` (a test reads all three), where the bar is tightest.
const WIDTHS: [u32; 22] = [1701, 1440, 1301, 1280, 1200, 1151, 1101, 1081, 1024, 1001, 961, 901, 768, 721, 720, 641, 601, 560, 481, 440, 390, 388];

/// What the bar holds, read from the page: one entry for each visible button, link, the "Demo project" chip and the brand, as `[name, left, right, cut, named]` in pixels.
const BAR: &str = "(() => { const bar = document.querySelector('[data-testid=app-header]'), box = e => e.getBoundingClientRect();
  const items = [...bar.querySelectorAll('button, a, input, [data-testid=demo-banner], .brand')].filter(e => e.getClientRects().length).map(e => ({ name: e.dataset.testid || e.className.toString().split(' ')[0] || e.tagName, left: box(e).left, right: box(e).right,
    top: box(e).top, bottom: box(e).bottom, cut: e.scrollWidth > e.clientWidth + 1, named: !!(e.getAttribute('aria-label') || e.innerText.trim() || e.textContent.trim()) }));
  return JSON.stringify({ width: innerWidth, page: document.documentElement.scrollWidth - innerWidth, bar: bar.scrollWidth - bar.clientWidth, items }); })()";

/// One button or link of the bar.
#[derive(serde::Deserialize, Clone)]
struct Item {
    name: String,
    left: f64,
    right: f64,
    top: f64,
    bottom: f64,
    /// Its words are wider than the box that holds them.
    cut: bool,
    /// It has words or an accessible name.
    named: bool,
}

/// The bar and the page, in pixels.
#[derive(serde::Deserialize, Clone)]
struct Bar {
    width: f64,
    /// How far the page, and the bar itself, are wider than the window.
    page: f64,
    bar: f64,
    items: Vec<Item>,
}

/// Everything of the bar can be seen and reached; the first fault found is the answer.
fn fits(at: &str, b: &Bar) -> Result<(), String> {
    if !b.items.iter().any(|i| i.name == "sign-out") {
        return Err(format!("{at}: Sign out is not in the bar"));
    }
    if b.page > 0.5 || b.bar > 0.5 {
        return Err(format!("{at}: the page is {:.0}px and the bar {:.0}px wider than the window", b.page, b.bar));
    }
    for (n, i) in b.items.iter().enumerate() {
        if i.left < -0.5 || i.right > b.width + 0.5 {
            return Err(format!("{at}: {} lies from {:.0} to {:.0}px in a window of {:.0}px", i.name, i.left, i.right, b.width));
        }
        if i.cut {
            return Err(format!("{at}: the words of {} are cut off", i.name));
        }
        if !i.named {
            return Err(format!("{at}: {} has no name", i.name));
        }
        for j in &b.items[n + 1..] {
            if i.right.min(j.right) - i.left.max(j.left) > 1.0 && i.bottom.min(j.bottom) - i.top.max(j.top) > 1.0 {
                return Err(format!("{at}: {} and {} lie over each other", i.name, j.name));
            }
        }
    }
    Ok(())
}

/// One round of the sweep: a text size, a direction of writing, and the short or a long name and address.
#[derive(Clone, Copy)]
struct Round {
    size: &'static str,
    dir: &'static str,
    long: bool,
}

impl Round {
    fn label(&self, width: u32) -> String {
        format!("the bar at {width}px, {}, {} text, {} name", self.dir, self.size, if self.long { "long" } else { "short" })
    }

    /// The name of the picture of this round (only the short name is drawn: the long one is the same bar with other words).
    fn shot(&self, width: u32) -> Option<String> {
        let rtl = if self.dir == "rtl" { "-rtl" } else { "" };
        (!self.long).then(|| format!("header-{}-{width}{rtl}", self.size))
    }
}

/// Every round: both sizes the bar gives way at, both directions, the demo's short name and a very long one.
fn rounds() -> Vec<Round> {
    let mut all = Vec::new();
    for size in ["larger", "large"] {
        for dir in ["ltr", "rtl"] {
            for long in [false, true] {
                all.push(Round { size, dir, long });
            }
        }
    }
    all
}

/// Load the page again, so each round starts from the demo's own short name, then put the size, the direction and, when asked, a long
/// name and address on it. A long round fails when the name and the address were not both replaced.
async fn set_up(a: &Admin, r: Round) -> Result<(), String> {
    a.goto("/admin/users").await?;
    a.wait("[data-testid=sign-out]").await?;
    let long = if r.long {
        "const t = [...document.querySelectorAll('.header-who div')]; const words = ['A very long family name of a person who signs in to the admin', 'a.very.long.address.of.a.person.who.signs.in@a-long-domain-of-an-organisation.example.com'];
         t.forEach((e, i) => { if (e.firstChild) { e.firstChild.nodeValue = words[i] || words[0]; done++; } });"
    } else {
        ""
    };
    let js = format!(
        "(() => {{ const h = document.documentElement; h.setAttribute('dir', '{}'); h.setAttribute('data-text-size', '{}'); let done = 0; {long} return done; }})()",
        r.dir, r.size
    );
    let done: u32 = a.eval(&js).await?;
    replaced(r, done)
}

/// A long round needs the name and the address both changed; otherwise it would measure the short name and say it did not.
fn replaced(r: Round, done: u32) -> Result<(), String> {
    if r.long && done < 2 {
        return Err(format!("{}: the long name and address were not put on the page ({done} of 2 words changed)", r.label(0)));
    }
    Ok(())
}

/// The bar of one round at each of [`WIDTHS`]; the first fault found is the answer.
async fn sweep(a: &Admin, r: Round) -> Result<(), String> {
    set_up(a, r).await?;
    for width in WIDTHS {
        a.resize(width, 900).await?;
        a.settled().await?;
        let text: String = a.eval(BAR).await?;
        let seen: Bar = serde_json::from_str(&text).map_err(|e| format!("{e}: {text}"))?;
        if let Some(file) = r.shot(width).and_then(|n| crate::env::review_shot(&n)) {
            a.screenshot(&file).await?;
        }
        fits(&r.label(width), &seen)?;
    }
    Ok(())
}

/// Put the window, the direction, the size and the name back, so the steps that follow find the browser as this one found it.
pub(super) async fn restore(a: &Admin) -> Result<(), String> {
    a.resize(1440, 900).await?;
    a.goto("/admin/users").await?;
    a.eval::<bool>("(() => { document.documentElement.setAttribute('dir', 'ltr'); document.documentElement.setAttribute('data-text-size', 'larger'); return true; })()").await?;
    a.wait("[data-testid=sign-out]").await
}

/// The answer of the sweep, or, when the browser could not be put back, that too: the steps after this one cannot be trusted then.
/// Restoring runs whatever the check says.
pub(super) async fn then_restore(check: impl Future<Output = Result<(), String>>, restore: impl Future<Output = Result<(), String>>) -> Result<(), String> {
    let checked = check.await;
    match (checked, restore.await) {
        (checked, Ok(())) => checked,
        (Ok(()), Err(r)) => Err(format!("the browser could not be put back after the bar check: {r}")),
        (Err(e), Err(r)) => Err(format!("{e} (and the browser could not be put back: {r})")),
    }
}

/// The bar in every [`Round`] at each of [`WIDTHS`]; whatever the result, the window, the direction, the size and the name are put back.
pub(crate) async fn all_inside(a: &Admin) -> Result<String, String> {
    a.goto("/admin/users").await?;
    a.wait("[data-testid=sign-out]").await?;
    let sweeps = async {
        for r in rounds() {
            sweep(a, r).await?;
        }
        Ok(())
    };
    then_restore(sweeps, restore(a)).await?;
    Ok("at the large and the largest size, with the short and a very long name, every button, the chip and the brand of the bar lie inside the window from 1701 to 388 px and just above each give-way point, in both directions, with no sideways scroll".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, left: f64, right: f64) -> Item {
        Item { name: name.into(), left, right, top: 10.0, bottom: 46.0, cut: false, named: true }
    }

    fn good() -> Bar {
        Bar { width: 1200.0, page: 0.0, bar: 0.0, items: vec![item("account-link", 800.0, 1000.0), item("sign-out", 1010.0, 1100.0)] }
    }

    #[test]
    fn a_bar_with_everything_inside_the_window_passes() {
        assert_eq!(fits("at 1200px", &good()), Ok(()));
    }

    #[test]
    fn a_bar_that_loses_something_is_a_fault() {
        let says = |b: Bar, why: &str| {
            let err = fits("at 1200px", &b).unwrap_err();
            assert!(err.contains(why), "{err}");
        };
        says(Bar { page: 40.0, ..good() }, "page is 40px");
        says(Bar { bar: 12.0, ..good() }, "bar 12px");
        says(Bar { items: vec![item("account-link", 800.0, 1000.0)], ..good() }, "Sign out is not in the bar");
        says(Bar { items: vec![item("sign-out", 1100.0, 1240.0)], ..good() }, "sign-out lies from 1100 to 1240px");
        says(Bar { items: vec![item("sign-out", -30.0, 60.0)], ..good() }, "lies from -30");
        says(Bar { items: vec![Item { cut: true, ..item("sign-out", 1010.0, 1100.0) }], ..good() }, "words of sign-out are cut off");
        says(Bar { items: vec![Item { named: false, ..item("sign-out", 1010.0, 1100.0) }], ..good() }, "sign-out has no name");
        says(Bar { items: vec![item("account-link", 800.0, 1050.0), item("sign-out", 1010.0, 1100.0)], ..good() }, "lie over each other");
    }

    #[test]
    fn buttons_side_by_side_or_one_above_the_other_do_not_overlap() {
        let mut b = good();
        b.items[1].left = 1000.0; // touching edges, no overlap
        assert_eq!(fits("at 1200px", &b), Ok(()));
        let mut b = good();
        b.items[0].right = 1100.0;
        b.items[0].top = 60.0;
        b.items[0].bottom = 90.0; // same columns, another row
        assert_eq!(fits("at 1200px", &b), Ok(()));
    }

    #[test]
    fn the_chip_and_the_brand_are_held_against_the_buttons() {
        assert!(BAR.contains("[data-testid=demo-banner]") && BAR.contains(".brand"));
        for name in ["demo-banner", "brand"] {
            let mut b = good();
            b.items.push(item(name, 900.0, 1050.0));
            let err = fits("at 1200px", &b).unwrap_err();
            assert!(err.contains(name) && err.contains("over each other"), "{err}");
        }
    }

    #[test]
    fn a_width_just_above_every_give_way_point_of_the_style_sheets_is_measured() {
        let css = include_str!("../../../../../admin/styles/layout/reading-header.css");
        let mut points = 0;
        for part in css.split("max-width: ").skip(1) {
            let n: u32 = part.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap();
            assert!(WIDTHS.contains(&(n + 1)), "no width of {} px, just above the point at {n} px", n + 1);
            points += 1;
        }
        assert!(points >= 7, "only {points} give-way points were found in the style sheet");
        // The bar's own rules in the other two, read from the files: a new point of the bar is noticed here.
        let shell = include_str!("../../../../../admin/styles/layout/shell.css");
        let reading = include_str!("../../../../../admin/styles/base/reading.css");
        for (file, css, least) in [("shell.css", shell, 6), ("reading.css", reading, 2)] {
            let points = super::super::reading_header_css::bar_points(css);
            assert!(points.len() >= least, "only {} give-way points were found in {file}", points.len());
            for n in points {
                assert!(WIDTHS.contains(&(n + 1)), "no width of {} px, just above the point at {n} px in {file}", n + 1);
            }
        }
    }

    #[test]
    fn a_long_round_needs_the_words_changed() {
        let all = rounds();
        let (short, long) = (all[0], all[1]);
        assert!(replaced(short, 0).is_ok());
        assert!(replaced(long, 2).is_ok());
        assert!(replaced(long, 1).unwrap_err().contains("1 of 2"));
        assert!(replaced(long, 0).is_err());
    }

    #[test]
    fn every_size_direction_and_name_is_a_round_and_only_the_short_name_is_drawn() {
        let all = rounds();
        assert_eq!(all.len(), 8);
        assert_eq!(all.iter().filter(|r| r.size == "large" && r.dir == "rtl" && r.long).count(), 1);
        assert_eq!(all.iter().filter(|r| r.shot(390).is_some()).count(), 4);
        assert_eq!(all[0].shot(390).as_deref(), Some("header-larger-390"));
        assert_eq!(all[2].shot(390).as_deref(), Some("header-larger-390-rtl"));
        assert!(all[0].label(1301).contains("1301px, ltr, larger text, short name"));
    }

    #[tokio::test]
    async fn a_fault_while_measuring_still_puts_the_browser_back_and_says_when_it_cannot() {
        for (check, back) in [(Ok(()), Ok(())), (Err("cut"), Ok(())), (Ok(()), Err("gone")), (Err("cut"), Err("gone"))] {
            let restored = std::cell::Cell::new(false);
            let restore = async {
                restored.set(true);
                back.map_err(String::from)
            };
            let said = then_restore(async { check.map_err(String::from) }, restore).await;
            assert!(restored.get(), "nothing was put back after {check:?}");
            assert_eq!(said.is_ok(), check.is_ok() && back.is_ok());
            let said = said.err().unwrap_or_default();
            assert!(said.contains(check.err().unwrap_or_default()) && said.contains(back.err().unwrap_or_default()), "{said}");
        }
    }
}
