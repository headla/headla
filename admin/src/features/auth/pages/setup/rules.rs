//! The setup form's rules: what is wrong with it, and the password checklist. The password is
//! judged by the same policy the server applies (`headla_core::password_policy`): the first
//! superuser has no second factor yet, so it is the length for an account without one. Pure
//! logic, so it can be tested without a browser.

use crate::i18n::t;
use headla_core::{
    check_password, is_context_specific, required_length, PolicyContext,
    DEFAULT_MIN_WITHOUT_TWO_FACTOR, MAX_PASSWORD_LEN,
};

/// The context words of the first account: the project's name and the email address.
fn context<'a>(project: &'a str, email: &'a str) -> PolicyContext<'a> {
    PolicyContext {
        project_name: project.trim(),
        email: email.trim(),
        ..PolicyContext::default()
    }
}

/// The first thing wrong with the form, in the order of its fields.
pub fn problem(project: &str, email: &str, password: &str, confirm: &str) -> Option<String> {
    if project.trim().is_empty() {
        return Some(t!("auth-setup-give-your-project-name"));
    }
    if !email.contains('@') {
        return Some(t!("auth-setup-enter-your-email-address"));
    }
    let need = required_length(DEFAULT_MIN_WITHOUT_TWO_FACTOR, false);
    if let Err(e) = check_password(password, need, &context(project, email)) {
        return Some(e.public_message());
    }
    if password != confirm {
        return Some(t!("common-two-passwords-don-t-match"));
    }
    None
}

/// The password rules as a checklist: (what is asked, met yet). Nothing is met or broken before a password is typed: the rules are then
/// `None`, plain bullets (issue #342: an empty box does not break "Not your email address"). There is no rule about letters, digits or
/// symbols (NIST SP 800-63B-4: no composition rules).
pub fn checks(password: &str, project: &str, email: &str) -> Vec<(String, Option<bool>)> {
    let len = password.chars().count();
    let need = required_length(DEFAULT_MIN_WITHOUT_TWO_FACTOR, false);
    let typed = !password.is_empty();
    let not_context =
        !password.trim().is_empty() && !is_context_specific(password, &context(project, email));
    vec![
        (
            t!("auth-setup-at-least-characters", need = need),
            typed.then_some((need..=MAX_PASSWORD_LEN).contains(&len)),
        ),
        (
            t!("auth-setup-not-your-email-address-or"),
            typed.then_some(not_context),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_problem_is_named_in_field_order() {
        let ok = (
            "Shop",
            "a@b.co",
            "correct horse battery",
            "correct horse battery",
        );
        assert_eq!(problem(ok.0, ok.1, ok.2, ok.3), None);
        assert_eq!(
            problem(" ", ok.1, ok.2, ok.3).as_deref(),
            Some("Give your project a name.")
        );
        assert_eq!(
            problem(ok.0, "nobody", ok.2, ok.3).as_deref(),
            Some("Enter your email address.")
        );
        assert_eq!(
            problem(ok.0, ok.1, "short1", "short1").as_deref(),
            Some("Passwords need at least 15 characters.")
        );
        assert_eq!(
            problem(ok.0, ok.1, ok.2, "another").as_deref(),
            Some("The two passwords don't match.")
        );
    }

    #[test]
    fn a_passphrase_of_lower_case_words_passes_and_the_project_name_does_not() {
        // Issue #65: no composition rule. Issue #67: context words, also with digits.
        let phrase = "sixteen lowercase words";
        assert_eq!(problem("Shop", "a@b.co", phrase, phrase), None);
        let named = "Shop 2026 2026 2026";
        assert!(problem("Shop", "a@b.co", named, named).is_some());
    }

    #[test]
    fn the_checklist_ticks_as_the_rules_are_met() {
        let met = |p: &str| {
            checks(p, "Shop", "a@b.co")
                .iter()
                .map(|c| c.1)
                .collect::<Vec<_>>()
        };
        let (yes, no) = (Some(true), Some(false));
        assert_eq!(
            met(""),
            vec![None, None],
            "nothing typed: neither met nor broken"
        );
        assert_eq!(met("abcdefghijklmno"), vec![yes, yes]);
        assert_eq!(met("abc123"), vec![no, yes]);
        assert_eq!(met("a good one 12345"), vec![yes, yes]);
        assert_eq!(met("A@B.co"), vec![no, no]);
        assert_eq!(met("Shop-2026"), vec![no, no]);
        assert_eq!(met(" "), vec![no, no], "a space is typed and breaks both");
        assert_eq!(
            checks("x", "Shop", "a@b.co").len(),
            2,
            "no letter-and-number line"
        );
    }
}
