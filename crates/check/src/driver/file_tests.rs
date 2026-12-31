//! Tests of the file chooser call (issue #228).
//!
//! Closest existing test: `texts_tests::the_wait_ends_on_the_wanted_text_and_returns_it` is the nearest driver test with no browser;
//! it tests a wait, not a path, so it cannot be extended. The browser side is run by the step `theme-import`.

use super::*;

#[test]
fn a_scratch_file_is_written_and_removed_with_its_guard() {
    let kept;
    {
        let file = Scratch::write("one.json", "{}").expect("a scratch file");
        kept = file.path().to_path_buf();
        assert!(kept.is_absolute());
        assert_eq!(std::fs::read_to_string(&kept).expect("readable"), "{}");
    }
    assert!(!kept.exists(), "the guard removes the file");
}

#[test]
fn a_name_with_a_folder_in_it_is_refused() {
    for name in ["../x.json", "a/b.json", "", ".."] {
        assert!(Scratch::write(name, "{}").is_err(), "{name:?}");
    }
}

#[test]
fn a_path_that_is_not_an_absolute_file_is_refused() {
    assert!(checked("relative.json".as_ref()).is_err());
    assert!(checked("/definitely/not/here.json".as_ref()).is_err());
}
