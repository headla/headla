//! Where a page title may break when it does not fit a line (issue #568). A title is words, and an email address or a file name is one
//! long word: it breaks after the `@` and, when a part is long, after its dots; a piece wider than the line ends in an ellipsis (the title is one line on a phone), never cut inside. The browser gets a break point (`<wbr>`) after each
//! piece; the text itself, and so what a screen reader and the tooltip say, is unchanged.

/// A part (the text between two `@`) at most this long is not broken at its dots: `example.com` stays whole.
const WHOLE: usize = 16;
/// A last piece this short (`com`) never stands alone on a line: no break point before it.
const TAIL: usize = 4;

/// The title cut after each `@`, and after the dots of a part that is too long for one line; joined again it is the title.
pub fn pieces(title: &str) -> Vec<String> {
    let mut out = vec![];
    for part in title.split_inclusive('@') {
        out.extend(dotted(part));
    }
    out
}

/// One part of an address cut after its dots when it is long; whole when it is short or when the cut would leave a lone tail.
fn dotted(part: &str) -> Vec<String> {
    if part.chars().count() <= WHOLE {
        return vec![part.to_string()];
    }
    let mut out: Vec<String> = part.split_inclusive('.').map(str::to_string).collect();
    if out.len() > 1 && out.last().is_some_and(|l| l.chars().count() <= TAIL) {
        let tail = out.pop().unwrap_or_default();
        if let Some(prev) = out.last_mut() {
            prev.push_str(&tail);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_address_breaks_only_after_the_at_sign() {
        assert_eq!(pieces("twofa@example.com"), ["twofa@", "example.com"]);
    }

    #[test]
    fn a_long_part_breaks_after_its_dots_but_keeps_a_short_tail_with_the_word_before() {
        assert_eq!(
            pieces("long.team.mailbox.person@example-organisation.com"),
            [
                "long.",
                "team.",
                "mailbox.",
                "person@",
                "example-organisation.com"
            ]
        );
    }

    #[test]
    fn a_name_with_spaces_stays_one_piece() {
        assert_eq!(pieces("Mara Lindqvist"), ["Mara Lindqvist"]);
        assert_eq!(pieces("J. Smith"), ["J. Smith"]);
    }

    #[test]
    fn pieces_joined_are_the_title() {
        for t in [
            "",
            "@",
            "a..b@",
            "twofa@example.co.uk",
            "Ünï@cödé.com",
            "long.team.mailbox.person@example-organisation.com",
        ] {
            assert_eq!(pieces(t).concat(), t);
        }
    }

    #[test]
    fn no_piece_is_empty() {
        assert!(pieces("a..b@@c").iter().all(|p| !p.is_empty()));
        assert!(pieces("").is_empty());
    }
}
