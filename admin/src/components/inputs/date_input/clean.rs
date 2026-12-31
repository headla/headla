//! What may be typed into a date or a time box (issue #278): a date has digits and the separators of the orders (`.`, `-`, `/`, a space), a time has digits,
//! `:`, `.`, a space and the letters of am and pm. Anything else never gets in, and pasted text is cleaned the same way (it is typed text
//! to the box). A text that has only the right characters and is still not a date or a time (`31.13.2026`, `25:99`) is not cleaned: the box
//! keeps it and says what is expected (see `TypedInput`).

/// The characters of `text` that a date may have.
pub fn clean_date(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '/' | ' '))
        .collect()
}

/// The characters of `text` that a time may have: digits, `:`, `.`, a space, and `a`, `p` and `m` in either case.
pub fn clean_time(text: &str) -> String {
    text.chars()
        .filter(|c| {
            c.is_ascii_digit()
                || matches!(c, ':' | '.' | ' ')
                || matches!(c.to_ascii_lowercase(), 'a' | 'p' | 'm')
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_typed_into_a_time_box_do_not_get_in_but_am_and_pm_do() {
        assert_eq!(clean_time("09:bv"), "09:");
        assert_eq!(clean_time("9:30 PM"), "9:30 PM");
        assert_eq!(clean_time("9.30 a.m."), "9.30 a.m.");
        assert_eq!(
            clean_time("12:00 amazing!"),
            "12:00 ama",
            "only the letters of am and pm stay"
        );
        assert_eq!(clean_time("T09:30Z"), "09:30");
        assert_eq!(clean_time("🕘 09:30"), " 09:30");
    }

    #[test]
    fn a_date_box_takes_digits_and_the_separators_of_the_orders() {
        assert_eq!(clean_date("2026-11-29"), "2026-11-29");
        assert_eq!(clean_date("29.11.2026"), "29.11.2026");
        assert_eq!(clean_date("11/29/2026"), "11/29/2026");
        assert_eq!(clean_date("29 Nov 2026"), "29  2026");
        assert_eq!(clean_date("abc12"), "12");
    }

    #[test]
    fn a_text_with_the_right_characters_is_left_as_it_is_even_when_it_is_no_date_or_time() {
        assert_eq!(clean_date("31.13.2026"), "31.13.2026");
        assert_eq!(clean_time("25:99"), "25:99");
    }
}
