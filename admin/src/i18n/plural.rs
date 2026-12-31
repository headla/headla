//! The plural category of a whole number in a language (CLDR plural rules, cldr.unicode.org), for the `{ $count -> [one] … }`
//! selectors of the message files. A language file names its rule in `language-plural`; this file holds the rule shapes by name.
//! A language the admin does not have uses English's.

use super::bundle::Catalogue;
use super::{key, languages};

/// The rule of one language: the category (`zero`, `one`, `two`, `few`, `many`, `other`) of `n`.
type Rule = fn(u64) -> &'static str;

/// One and other (English).
fn one_other(n: u64) -> &'static str {
    if n == 1 {
        "one"
    } else {
        "other"
    }
}

/// Zero and one are "one" (French).
fn zero_one_other(n: u64) -> &'static str {
    if n <= 1 {
        "one"
    } else {
        "other"
    }
}

/// Arabic: six forms.
fn arabic(n: u64) -> &'static str {
    match (n, n % 100) {
        (0, _) => "zero",
        (1, _) => "one",
        (2, _) => "two",
        (_, 3..=10) => "few",
        (_, 11..=99) => "many",
        _ => "other",
    }
}

/// The rule shapes, by the name a language file gives them in its `language-plural` message.
const RULES: &[(&str, Rule)] = &[
    ("one-other", one_other),
    ("zero-one-other", zero_one_other),
    ("arabic", arabic),
];

/// The rule shape named `name` in the registry (the one place that looks a name up).
pub(super) fn rule(name: &str) -> Option<Rule> {
    let name = name.trim();
    RULES.iter().find(|(n, _)| *n == name).map(|(_, r)| *r)
}

/// Is `name` a rule shape of the registry?
#[cfg(test)]
pub(super) fn is_rule(name: &str) -> bool {
    rule(name).is_some()
}

/// What is wrong with the rule of a catalogue (none named, or one the registry lacks), for the console; `None` when it has a known rule.
pub(super) fn problem_in(catalogue: &Catalogue) -> Option<String> {
    match catalogue.get(key!("language-plural")) {
        None => Some("language-plural is missing, so English's plural rule is used".to_string()),
        Some(name) if rule(name).is_none() => Some(format!(
            "language-plural \"{}\" is not a known rule, so English's plural rule is used",
            name.trim()
        )),
        Some(_) => None,
    }
}

/// The category of `n` by the rule the catalogue names in `language-plural`; a catalogue without a known rule uses English's.
pub(super) fn category_in(catalogue: &Catalogue, n: u64) -> &'static str {
    let rule = catalogue
        .get(key!("language-plural"))
        .and_then(rule)
        .unwrap_or(one_other as Rule);
    rule(n)
}

/// What `find` gives for the exact `tag`; only when it gives nothing, what it gives for the tag `negotiate` picks.
pub(super) fn exact_then_negotiated<T>(
    tag: &str,
    find: impl Fn(&str) -> Option<T>,
    negotiate: impl Fn(&str) -> String,
) -> Option<T> {
    find(tag).or_else(|| find(&negotiate(tag)))
}

/// The category of `n` in the language `tag` (`ar`, `pt-BR`); a tag the admin does not have uses English's rule. A known catalogue
/// without a known rule is written to the console once per call, so a language file that lost its rule is noticed.
pub fn category(tag: &str, n: u64) -> &'static str {
    let catalogue = exact_then_negotiated(tag, languages::catalogue, languages::negotiate);
    catalogue.map_or_else(
        || one_other(n),
        |c| {
            if let Some(why) = problem_in(c) {
                crate::platform::console::failed("plural", &why);
            }
            category_in(c, n)
        },
    )
}
