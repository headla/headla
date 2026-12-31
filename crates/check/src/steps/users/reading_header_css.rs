//! The give-way points of the bar at the top, read from `shell.css` (issue #1967): every `@media` block of that file that styles the bar
//! gives one point, so a new rule of the bar is noticed by the test that holds the list of measured widths (`reading_header.rs`).
//! The closest test is `a_width_just_above_every_give_way_point_of_the_style_sheets_is_measured` in `reading_header.rs`, which reads
//! `reading-header.css` the same way for its own points; it cannot read this file as well within 300 lines.

#![cfg(test)]

/// What a block must style to be a rule of the bar.
const BAR: [&str; 6] = [".header", ".brand", ".demo-banner", ".sign-out-label", ".nav-toggle", ".search-launcher"];

/// The css without its comments (a comment may hold a brace or the word `@media`).
fn bare(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start..].find("*/").map_or("", |end| &rest[start + end + 2..]);
    }
    out.push_str(rest);
    out
}

/// The `max-width` of each top-level `@media` block that styles the bar, in pixels.
pub(super) fn bar_points(css: &str) -> Vec<u32> {
    let css = bare(css);
    let (mut points, mut at) = (Vec::new(), 0);
    while let Some(found) = css[at..].find("@media") {
        let start = at + found;
        let Some(open) = css[start..].find('{').map(|i| start + i) else { break };
        let (mut depth, mut end) = (0_u32, css.len());
        for (i, c) in css[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' if depth == 1 => {
                    end = open + i;
                    break;
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        if BAR.iter().any(|s| css[open..end].contains(s)) {
            for part in css[start..open].split("max-width: ").skip(1) {
                points.extend(part.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u32>());
            }
        }
        at = end.max(start + 1);
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_blocks_that_style_the_bar_give_a_point() {
        let css = "/* @media (max-width: 111px) { .header { } } */
            @media (max-width: 1100px) { .header-project { display: none; } }
            @media (max-width: 900px) { .a { } .header-who, .sign-out-label { display: none; } .b { } }
            @media (min-width: 601px) and (max-width: 1366px) { .hub-nav { flex-wrap: wrap; } }
            @media (max-width: 439px) { .header [data-testid=theme-menu] { display: none; } }";
        assert_eq!(bar_points(css), vec![1100, 900, 439]);
    }

    #[test]
    fn a_style_sheet_without_media_blocks_has_no_points() {
        assert!(bar_points(".header { display: flex; }").is_empty());
        assert!(bar_points("@media (max-width: 10px)").is_empty());
    }

    #[test]
    fn the_bar_rules_of_the_real_shell_sheet_are_found() {
        let points = bar_points(include_str!("../../../../../admin/styles/layout/shell.css"));
        for n in [1100, 1000, 900, 480, 439] {
            assert!(points.contains(&n), "the point at {n} px was not found: {points:?}");
        }
    }
}
