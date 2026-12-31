//! A look check that finds none of the elements it measures fails and says what was missing (issue #1245). A script that loops over rows,
//! boxes or cells answers "no fault" when the loop has nothing to run on, so a page that lost its rows passes. Every such check counts what
//! it measured and gives the count to one of the two helpers here: `nothing!` in a script, `measured` in Rust. Both write one sentence, so a
//! report names the check and the missing part the same way wherever the count is taken.

/// The words that every "nothing measured" fault holds, so a test can look for them in any script's answer.
pub(crate) const NOTHING: &str = "measured nothing";

/// The sentence for a script, as a literal that `concat!` takes: `nothing!("the eye rule", "list rows")`. A script puts it in quotes of its own.
macro_rules! nothing {
    ($check:literal, $what:literal) => {
        concat!($check, " measured nothing: no ", $what, " on the page")
    };
}
pub(crate) use nothing;

/// The fault of a check that measured `count` of `what`: nothing when it measured some, else the sentence that names the check and the part.
pub(crate) fn measured(check: &str, what: &str, count: usize) -> Result<(), String> {
    if count > 0 {
        return Ok(());
    }
    Err(format!("{check} {NOTHING}: no {what} on the page"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `rules_are_read_from_the_start_of_each_fault` (`steps/ui/faults/fixture.rs`); it reads the answer of the audit and
    // knows no count, so the sentence of an empty measure has a test of its own.
    #[test]
    fn a_count_of_none_fails_and_names_the_check_and_the_missing_part() {
        assert_eq!(measured("the eye rule", "list rows", 1), Ok(()));
        assert_eq!(measured("the eye rule", "list rows", 40), Ok(()));
        assert_eq!(
            measured("the eye rule", "list rows", 0),
            Err("the eye rule measured nothing: no list rows on the page".to_string())
        );
    }

    #[test]
    fn the_script_sentence_is_the_one_the_rust_helper_writes() {
        let in_script = nothing!("the eye rule", "list rows");
        assert_eq!(
            measured("the eye rule", "list rows", 0),
            Err(in_script.to_string())
        );
        assert!(in_script.contains(NOTHING));
    }
}
