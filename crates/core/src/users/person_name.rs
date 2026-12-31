//! The first and the last name of a person: how long one may be (issue #1883).

use crate::error::{ApiError, ApiResult};

/// Longest first name, and longest last name, of a person.
pub const MAX_PERSON_NAME_LEN: usize = 100;

/// The name `text` as it is stored, without the spaces around it; one that is too long is a problem on `field`. It may be empty.
pub fn check_person_name(field: &str, text: &str) -> ApiResult<String> {
    let name = text.trim();
    if name.chars().count() > MAX_PERSON_NAME_LEN {
        return Err(ApiError::field(
            field,
            format!("The name can have at most {MAX_PERSON_NAME_LEN} characters."),
        ));
    }
    Ok(name.to_string())
}

/// The first and the last name in the whole name `text` that a sign-in provider gives, as they are stored: split at the first space,
/// without the spaces around them, and cut to the longest length, because the person cannot correct them there (issue #1990).
pub fn split_person_name(text: &str) -> (String, String) {
    let whole = text.trim();
    let (first, last) = whole.split_once(' ').unwrap_or((whole, ""));
    (cut(first), cut(last))
}

/// The start of `name` that fits, with no space around it, not even where it was cut.
fn cut(name: &str) -> String {
    let start: String = name.trim().chars().take(MAX_PERSON_NAME_LEN).collect();
    start.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    // New: the closest, `check_name` of the project's name in `settings_tests.rs`, refuses an empty name and names its own field.
    use super::*;

    #[test]
    fn a_name_is_trimmed_and_has_at_most_100_characters() {
        let longest = "é".repeat(100);
        for (sent, stored) in [("", ""), ("  ", ""), (" Ann ", "Ann"), (&longest, &longest)] {
            assert_eq!(check_person_name("first_name", sent), Ok(stored.into()));
        }
        let said = "The name can have at most 100 characters.";
        assert_eq!(
            check_person_name("last_name", &"é".repeat(101)),
            Err(ApiError::field("last_name", said))
        );
    }

    /// Not in the test above: that name is one part and is refused when it is too long; this one is split and cut.
    #[test]
    fn a_whole_name_is_split_at_the_first_space_trimmed_and_cut() {
        let (long, most) = ("é".repeat(101), "é".repeat(100));
        let both_long = format!("{long} {long}");
        let cut_at_a_space = format!("Ann {} Berg", "é".repeat(99));
        let before_the_space = "é".repeat(99);
        for (sent, first, last) in [
            ("", "", ""),
            ("  ", "", ""),
            (" Ann ", "Ann", ""),
            ("Ann Berg", "Ann", "Berg"),
            ("Ann  Berg", "Ann", "Berg"),
            (" Ann Berg ", "Ann", "Berg"),
            ("Nia van Dam", "Nia", "van Dam"),
            (&both_long, &most, &most),
            (&cut_at_a_space, "Ann", &before_the_space),
        ] {
            let stored = (first.to_string(), last.to_string());
            assert_eq!(split_person_name(sent), stored, "{sent:?}");
        }
    }
}
