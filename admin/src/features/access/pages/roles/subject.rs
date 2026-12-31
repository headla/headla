//! Who a sentence about a role is about (issue #106): "Editors can edit articles", not "Editor can edit articles". The name of a role is
//! a person's job, so a sentence uses its plural; the two roles that are given to people automatically have plain words of their own
//! ("Visitors who are not signed in"). A name that is a plural already is said as "People with the role Reviewers". The plural is the English one; the other languages keep the name as it is written.

use crate::i18n::{isolate, t};
use headla_core::{ANON_ROLE, AUTHENTICATED_ROLE};

/// The plural of a name in English: "Editor" is "Editors", "Secretary" is "Secretaries", "Boss" is "Bosses". A name that does not end
/// in a letter ("Reviewer 106") has none.
fn plural(name: &str) -> String {
    if !name.ends_with(char::is_alphabetic) {
        return name.to_string();
    }
    let lower = name.to_lowercase();
    let vowel_before_y = lower
        .chars()
        .rev()
        .nth(1)
        .is_some_and(|c| "aeiou".contains(c));
    if ["s", "x", "z", "ch", "sh"]
        .iter()
        .any(|e| lower.ends_with(e))
    {
        format!("{name}es")
    } else if lower.ends_with('y') && !vowel_before_y && name.chars().count() > 1 {
        let stem: String = name.chars().take(name.chars().count() - 1).collect();
        [stem.as_str(), "i", "es"].concat()
    } else {
        format!("{name}s")
    }
}

/// Does the name read as a plural already ("Reviewers", "News editors")? "Boss" does not: its last two letters are "ss".
fn is_plural(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with('s') && !lower.ends_with("ss")
}

/// The subject of a sentence about the role `id` called `name`.
pub fn subject(id: &str, name: &str) -> String {
    match id {
        ANON_ROLE => t!("access-subject-anon"),
        AUTHENTICATED_ROLE => t!("access-subject-authenticated"),
        _ if is_plural(name) => t!("access-subject-role", name = isolate(name)),
        _ => t!(
            "access-subject-name",
            name = isolate(name),
            plural = isolate(&plural(name))
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_made_plural_the_english_way() {
        assert_eq!(plural("Editor"), "Editors");
        assert_eq!(plural("Secretary"), "Secretaries");
        assert_eq!(plural("Boss"), "Bosses");
        assert_eq!(plural("Guy"), "Guys");
        // A name that ends in a number has no plural (issue #1350).
        assert_eq!(plural("Reviewer 106"), "Reviewer 106");
    }

    #[test]
    fn the_automatic_roles_have_plain_words_and_the_others_their_plural() {
        assert_eq!(
            subject(ANON_ROLE, "Anonymous"),
            "Visitors who are not signed in"
        );
        assert_eq!(subject(AUTHENTICATED_ROLE, "Signed in"), "Signed-in users");
        assert_eq!(subject("editor", "Editor"), "Editors");
        // Issue #1574: a name that is a plural already gets no second one.
        assert_eq!(subject("r1", "Reviewers"), "People with the role Reviewers");
        assert_eq!(subject("r2", "Boss"), "Bosses");
    }
}
