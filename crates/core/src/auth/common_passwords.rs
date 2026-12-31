//! The password policy's list of common passwords and obvious patterns.
//!
//! The data is two sorted lists of lower-case words (see `data/README.md` for the sources
//! and licences): `common-base.txt`, the 10,000 most common passwords, and
//! `common-long.txt`, the common passwords of 12 characters or more (the shortest password
//! Headla accepts), so the usual "word and a few digits" choices are caught too.

use std::collections::HashSet;
use std::sync::OnceLock;

const BASE: &str = include_str!("../../data/common-base.txt");
const LONG: &str = include_str!("../../data/common-long.txt");

/// A word needs at least this many letters to count as the base of "word + digits".
const MIN_BASE: usize = 4;

fn words(text: &'static str) -> HashSet<&'static str> {
    text.lines().filter(|l| !l.is_empty()).collect()
}

fn base() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| words(BASE))
}

fn long() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| words(LONG))
}

/// Is `word` (lower case) an entry of one of the two lists?
fn listed(word: &str) -> bool {
    base().contains(word) || long().contains(word)
}

/// Is `password` on the list of common passwords, alone or as a common word with only
/// digits and symbols added at the end ("Summer2024!!")?
pub fn is_common(password: &str) -> bool {
    let word = password.trim().to_lowercase();
    if listed(&word) {
        return true;
    }
    let stem = word.trim_end_matches(|c: char| !c.is_alphabetic());
    stem.chars().count() >= MIN_BASE && stem != word && listed(stem)
}

/// Is `password` made of too few different characters ("aaaaaaaaaaaa", "abababababab") or
/// a run of consecutive ones ("abcdefghijkl", "123456789012")?
pub fn is_patterned(password: &str) -> bool {
    let chars: Vec<char> = password.to_lowercase().chars().collect();
    let distinct: HashSet<&char> = chars.iter().collect();
    if chars.len() >= 4 && distinct.len() <= 3 {
        return true;
    }
    let digits = chars.iter().all(char::is_ascii_digit);
    // Digits go round (…8, 9, 0, 1…); letters and symbols go by their code.
    let run = |next: i64| {
        chars.windows(2).all(|w| {
            let gap = i64::from(u32::from(w[1])) - i64::from(u32::from(w[0]));
            if digits {
                gap.rem_euclid(10) == next.rem_euclid(10)
            } else {
                gap == next
            }
        })
    };
    chars.len() >= 4 && (run(1) || run(-1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_passwords_are_found_in_any_case_and_with_digits_added() {
        for p in [
            "password",
            "PassWord1234",
            "iloveyou1234",
            "qwertyuiop12",
            "Summer2024!!",
        ] {
            assert!(is_common(p), "{p}");
        }
        assert!(is_common("  password  "), "spaces around are ignored");
        assert!(!base().contains("administrator"), "in the long list only");
        assert!(is_common("Administrator"), "a long entry");
        assert!(is_common("Administrator2026!"), "with digits added");
    }

    /// The closest test is `common_passwords_are_found_in_any_case_and_with_digits_added`; it asks for single words, and would not see
    /// an entry that is lost or written so that no password can equal it.
    #[test]
    fn the_lists_are_whole_and_every_entry_can_be_found() {
        for (list, entries) in [(BASE, 10_001), (LONG, 1_194)] {
            let lines: Vec<&str> = list.lines().collect();
            assert_eq!(lines.len(), entries);
            assert!(lines.is_sorted_by(|a, b| a < b), "sorted, none twice");
            for line in lines {
                assert!(
                    line == line.trim() && line == line.to_lowercase(),
                    "{line:?}"
                );
            }
        }
    }

    #[test]
    fn a_passphrase_or_a_random_one_is_not_common() {
        for p in [
            "correct horse battery staple",
            "t7#Kq9!vZp2@Lm5x",
            "my dog ate 3 blue shoes",
            "the 4 seasons",
        ] {
            assert!(!is_common(p), "{p}");
        }
    }

    // Extends the two tests above for the merge gate's mutants of `listed` and `is_common`
    // (always true, `&&` read as `||`): each assertion below fails at once on one of them.
    #[test]
    fn an_unlisted_password_is_not_common_even_with_digits_added() {
        for p in [
            "Vortex-Plum-Ladder-93!kQ-Mango7",
            "Quixotevelvetlamp2024!",
            "quixotevelvetlamp",
        ] {
            assert!(!is_common(p), "{p}");
        }
        assert!(!listed("quixotevelvetlamp"), "a word on no list");
        assert!(listed("password"), "a base list word");
        assert!(is_common("Monkey2024!!"), "a common word plus digits");
    }

    #[test]
    fn a_short_stem_does_not_make_a_password_common() {
        assert!(!is_common("ab1234567890xyz"));
    }

    #[test]
    fn repeats_and_runs_are_patterned() {
        for p in [
            "aaaaaaaaaaaa",
            "abababababab",
            "121212121212",
            "abcdefghijkl",
            "123456789012",
            "zyxwvutsrqpo",
        ] {
            assert!(is_patterned(p), "{p}");
        }
        for p in ["correct horse", "t7#Kq9!vZp2@", "abcdefgh1jkl"] {
            assert!(!is_patterned(p), "{p}");
        }
    }
}
