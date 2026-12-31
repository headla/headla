//! A day written with its month in words ("Jan 4, 2027"), as the date box with `words` shows it (issue #1519). The box reads its own text back
//! whatever it held before, so a text that is edited (the last character deleted and typed again) or pasted is the day it says. The names of the
//! months are the ones the admin writes (`i18n::dates::calendar_day`), so what is read is what is shown. A text is read when it has one day of one
//! or two digits, one year of four digits and the words of exactly one month; any other text is not a day in words.

use headla_core::time::Date;

/// The digit 0 of each set of digits a browser may write in a language of the admin: Arabic, and Persian (also written in Arabic).
/// The nine others follow it in Unicode.
const ZEROS: [char; 2] = ['\u{0660}', '\u{06F0}'];

/// A digit of the language ("٤") as the ASCII digit of the same value; any other character stays as it is.
fn ascii_digit(c: char) -> char {
    ZEROS
        .iter()
        .find_map(|zero| char::from_digit(u32::from(c).checked_sub(u32::from(*zero))?, 10))
        .unwrap_or(c)
}

/// The parts of a text between spaces and the signs `, . - /`, with every digit in ASCII.
fn tokens(text: &str) -> Vec<String> {
    let text: String = text.chars().map(ascii_digit).collect();
    text.split(|c: char| c.is_whitespace() || matches!(c, ',' | '.' | '-' | '/'))
        .filter(|t| !t.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn is_number(token: &str) -> bool {
    token.chars().all(|c| c.is_ascii_digit())
}

/// The words (no numbers) of month `m` as the admin writes a day of it: ["jan"] in English, ["de", "ene", "de"] where the language says so.
fn month_words(m: u32) -> Vec<String> {
    let day = crate::i18n::dates::calendar_day(&format!("2027-{m:02}-15"), &crate::i18n::env());
    let mut words = tokens(&day.unwrap_or_default());
    words.retain(|t| !t.chars().any(|c| c.is_numeric()));
    words
}

/// The day that `text` says in words, or None when it is not one (a day in digits, another month name, a missing year ...).
pub fn read_day(text: &str) -> Option<Date> {
    read_with(text, month_words)
}

/// [`read_day`] with the words of each month given by `month_words`.
fn read_with(text: &str, month_words: impl Fn(u32) -> Vec<String>) -> Option<Date> {
    let (numbers, words): (Vec<String>, Vec<String>) =
        tokens(text).into_iter().partition(|t| is_number(t));
    if numbers.len() != 2 || words.is_empty() {
        return None;
    }
    let (year, day) = match (numbers[0].len(), numbers[1].len()) {
        (4, 1 | 2) => (&numbers[0], &numbers[1]),
        (1 | 2, 4) => (&numbers[1], &numbers[0]),
        _ => return None,
    };
    let month = (1..=12).find(|m| month_words(*m) == words)?;
    Date::new(year.parse().ok()?, month, day.parse().ok()?)
}

/// What a box that writes days in words keeps of typed or pasted text (issue #278): digits (also those of the language), spaces (a month of two
/// words has a no-break space between them in some regions), the separators `.`, `,`, `-`, `/` and the letters of the month names; any other letter
/// or sign never gets in.
pub fn clean_words(text: &str) -> String {
    clean_with(text, month_words)
}

/// [`clean_words`] with the words of each month given by `month_words`.
fn clean_with(text: &str, month_words: impl Fn(u32) -> Vec<String>) -> String {
    let letters: String = (1..=12).flat_map(month_words).collect();
    text.chars()
        .filter(|c| {
            ascii_digit(*c).is_ascii_digit()
                || c.is_whitespace()
                || matches!(c, '.' | ',' | '-' | '/')
                || c.to_lowercase().all(|l| letters.contains(l))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_in_words_is_read_in_either_order_and_any_case() {
        let jan4 = Date::new(2027, 1, 4);
        assert_eq!(read_day("Jan 4, 2027"), jan4);
        assert_eq!(read_day("4 jan 2027"), jan4);
        assert_eq!(read_day("  JAN 4 2027 "), jan4);
        assert_eq!(read_day("Dec 30, 2090"), Date::new(2090, 12, 30));
    }

    #[test]
    fn text_that_is_not_a_whole_day_in_words_is_not_read() {
        for text in [
            "Jan 4, 202",
            "Jan 4,",
            "Jan 2027",
            "4 2027",
            "Foo 4, 2027",
            "Jan 32, 2027",
            "Feb 30, 2027",
            "01/04/2027",
            "",
        ] {
            assert_eq!(read_day(text), None, "{text}");
        }
    }

    // The sequence the box goes through (closest test: `a_box_with_the_month_in_words_takes_its_own_text_back`, which passes the text by hand).
    #[test]
    fn deleting_the_last_character_and_typing_it_again_leaves_a_valid_day() {
        let step = |text: &str| read_day(text).is_some();
        assert!(step("Jan 4, 2027"));
        assert!(!step("Jan 4, 202"), "half a year is no day");
        assert!(step("Jan 4, 2027"), "the same text is the day again");
    }

    // A browser set to `ar-EG` writes the box with the digits of the language; the closest test above reads English text only.
    #[test]
    fn a_day_in_the_digits_of_the_language_is_the_day_it_says() {
        let jan4 = Date::new(2027, 1, 4);
        crate::i18n::set_language("ar");
        assert_eq!(read_day("٤ يناير ٢٠٢٧"), jan4);
        assert_eq!(read_day("۴ يناير ۲۰۲۷"), jan4, "Persian digits");
        assert_eq!(read_day("٤ يناير ٢٠٢"), None, "half a year is no day");
        assert_eq!(clean_words("٤ يناير ٢٠٢٧"), "٤ يناير ٢٠٢٧");
        let written = crate::i18n::dates::calendar_day("2027-01-04", &crate::i18n::env()).unwrap();
        assert_eq!(read_day(&written), jan4, "{written}");
        let native = written.replace('4', "٤").replace("2027", "٢٠٢٧");
        assert_eq!(read_day(&native), jan4, "{native}");
        crate::i18n::set_language("en");
    }

    // October in Iraq: a no-break space stands between the two words of its name. Outside the browser no month has one, so its words are given here.
    #[test]
    fn a_month_of_two_words_with_a_no_break_space_is_kept_and_read() {
        let october = "٤ تشرين\u{A0}الأول ٢٠٢٧";
        let months = |m: u32| match m {
            10 => tokens("تشرين\u{A0}الأول"),
            m => vec![format!("other{m}")],
        };
        assert_eq!(clean_with(october, months), october);
        assert_eq!(read_with(october, months), Date::new(2027, 10, 4));
    }

    #[test]
    fn every_digit_of_a_language_is_its_ascii_digit_and_nothing_else_is_changed() {
        for digits in ["٠١٢٣٤٥٦٧٨٩", "۰۱۲۳۴۵۶۷۸۹", "0123456789"] {
            let read: String = digits.chars().map(ascii_digit).collect();
            assert_eq!(read, "0123456789", "{digits}");
        }
        for other in ['a', 'ي', '\u{065F}', '\u{066A}', '\u{06FA}'] {
            assert_eq!(ascii_digit(other), other);
        }
    }

    #[test]
    fn only_digits_separators_and_the_letters_of_the_months_get_in() {
        assert_eq!(clean_words("Jan 4, 2027"), "Jan 4, 2027");
        assert_eq!(clean_words("q!x12"), "12");
        assert_eq!(clean_words("Jan<z>4"), "Jan4");
        assert_eq!(clean_words("🙂 Dec-30/2090"), " Dec-30/2090");
        assert_eq!(
            clean_words("01/04/2027²½Ⅳ"),
            "01/04/2027",
            "signs that are numbers but no digits"
        );
    }
}
