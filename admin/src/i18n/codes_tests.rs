//! The words of stored codes: the catalogue's message for a known code, Title Case for any other.

use super::*;
use crate::i18n::set_language;

#[test]
fn a_known_code_has_its_words_and_another_code_is_in_title_case() {
    set_language("en");
    assert_eq!(label("select"), "Select");
    assert_eq!(label("suspended"), "Suspended");
    assert_eq!(label("some_new_code"), "Some new code");
}

#[test]
fn a_known_code_is_written_in_the_language_of_the_admin() {
    set_language("ar");
    assert_eq!(label("delete"), "حذف");
    assert_eq!(label("some_new_code"), "Some new code");
    set_language("en");
}
