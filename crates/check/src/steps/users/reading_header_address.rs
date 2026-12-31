//! The address in the bar at the top (issue #1967): at 1440 px and the usual size of the text an ordinary address is shown whole, and the
//! full name and address are in the title of the link; a very long address ends in dots and the bar still lies inside the window.
//! The closest test is `reading_header.rs` (the sweep of the same bar at every width with a short and a long name); it replaces the words
//! to measure the same way, but it only asks that nothing is cut off, which a cap of the box also passes, so the whole address is a check of its own.

use crate::driver::Admin;

/// An ordinary address of a person at a company, and its name.
const USUAL: [&str; 2] = ["Firstname Lastname", "firstname.lastname@company.com"];
/// An address no bar has room for.
const LONG: [&str; 2] = ["A very long family name of a person who signs in to the admin", "a.very.long.address.of.a.person.who.signs.in@a-long-domain-of-an-organisation.example.com"];

/// Put the usual size, a wide window and these words on the page; how many of the two lines were changed.
fn put(words: [&str; 2]) -> String {
    format!(
        "(() => {{ document.documentElement.setAttribute('data-text-size', 'default'); let done = 0; const w = {words:?};
          document.querySelectorAll('.header-who > div').forEach((e, i) => {{ if (e.firstChild) {{ e.firstChild.nodeValue = w[i]; done++; }} }}); return done; }})()"
    )
}

/// The address line of the bar, the bar and the page, in pixels.
const MEASURE: &str = "(() => { const q = s => document.querySelector(s), box = e => e.getBoundingClientRect(), line = q('.header-who > div:last-child'), s = getComputedStyle(line);
  return JSON.stringify({ text: line.textContent, scroll: line.scrollWidth, client: line.clientWidth, dots: s.textOverflow === 'ellipsis' && s.overflowX === 'hidden',
    page: document.documentElement.scrollWidth - innerWidth, bar: q('[data-testid=app-header]').scrollWidth - q('[data-testid=app-header]').clientWidth, width: innerWidth,
    sign_out: box(q('[data-testid=sign-out]')).right, account: box(q('[data-testid=account-link]')).left, search: box(q('.header .search-launcher')).right }); })()";

#[derive(serde::Deserialize)]
struct Seen {
    text: String,
    scroll: f64,
    client: f64,
    dots: bool,
    page: f64,
    bar: f64,
    width: f64,
    sign_out: f64,
    account: f64,
    search: f64,
}

/// Whether the address is whole (`whole`) or ends in dots, and in both cases the bar lies inside the window and clear of the search box.
fn judge(s: &Seen, whole: bool) -> Result<(), String> {
    let cut = s.scroll > s.client + 1.0;
    if whole && cut {
        return Err(format!("the address {} is cut ({:.0}px of {:.0}px), though an ordinary address has room at 1440px", s.text, s.client, s.scroll));
    }
    if !whole && !(cut && s.dots) {
        return Err(format!("a very long address must end in dots (cut: {cut}, dots: {})", s.dots));
    }
    if s.page > 0.5 || s.bar > 0.5 || s.sign_out > s.width + 0.5 {
        return Err(format!("the bar does not fit: page {:.0}px, bar {:.0}px wider, Sign out ends at {:.0} of {:.0}px", s.page, s.bar, s.sign_out, s.width));
    }
    if s.account < s.search - 0.5 {
        return Err(format!("the account starts at {:.0}px, over the search box that ends at {:.0}px", s.account, s.search));
    }
    Ok(())
}

async fn measure(a: &Admin, words: [&str; 2], whole: bool) -> Result<(), String> {
    let done: u32 = a.eval(&put(words)).await?;
    if done < 2 {
        return Err(format!("the name and the address were not both put on the page ({done} of 2)"));
    }
    a.settled().await?;
    let text: String = a.eval(MEASURE).await?;
    judge(&serde_json::from_str(&text).map_err(|e| format!("{e}: {text}"))?, whole)
}

/// The usual and the very long address at 1440 px, the title of the link, and the browser as it was (larger text, the demo's own words).
async fn check(a: &Admin) -> Result<(), String> {
    a.resize(1440, 900).await?;
    a.goto("/admin/users").await?;
    a.wait("[data-testid=sign-out]").await?;
    let title: String = a.eval("(() => { const l = document.querySelector('[data-testid=account-link]'); const w = [...l.querySelectorAll('.header-who > div')].map(e => e.textContent); return l.title + '|' + w.join('|'); })()").await?;
    let parts: Vec<&str> = title.split('|').collect();
    if parts.len() < 3 || !parts[1..].iter().all(|w| parts[0].contains(w)) {
        return Err(format!("the title of the account link does not hold the full name and address: {title}"));
    }
    measure(a, USUAL, true).await?;
    measure(a, LONG, false).await
}

/// The check; whatever the result, the page is loaded again and the larger text put back for the steps after it.
pub(crate) async fn whole(a: &Admin) -> Result<String, String> {
    super::reading_header::then_restore(check(a), super::reading_header::restore(a)).await?;
    Ok("at 1440 px and the usual text size an ordinary address is whole and a very long one ends in dots, with the full name and address in the link's title".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen() -> Seen {
        Seen { text: "a@b.c".into(), scroll: 100.0, client: 100.0, dots: true, page: 0.0, bar: 0.0, width: 1440.0, sign_out: 1420.0, account: 900.0, search: 840.0 }
    }

    #[test]
    fn a_whole_address_and_a_cut_one_are_told_apart() {
        assert_eq!(judge(&seen(), true), Ok(()));
        let cut = Seen { client: 60.0, ..seen() };
        assert!(judge(&cut, true).unwrap_err().contains("is cut"));
        assert_eq!(judge(&cut, false), Ok(()));
        assert!(judge(&seen(), false).unwrap_err().contains("end in dots"));
        assert!(judge(&Seen { dots: false, ..cut }, false).is_err());
    }

    #[test]
    fn a_bar_wider_than_the_window_or_over_the_search_box_is_a_fault() {
        for bad in [Seen { page: 9.0, ..seen() }, Seen { bar: 9.0, ..seen() }, Seen { sign_out: 1500.0, ..seen() }, Seen { account: 800.0, ..seen() }] {
            assert!(judge(&bad, true).is_err());
        }
    }

    #[test]
    fn the_words_are_put_on_both_lines_at_the_usual_size() {
        let js = put(USUAL);
        assert!(js.contains("'default'") && js.contains("firstname.lastname@company.com"));
    }
}
