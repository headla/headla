//! Tests of what a field patch does to the search of the field: hiding it switches its search off, and a field that is not searched is not
//! searched by its words either (issue #1008).

use super::*;
use crate::testing::articles;

#[test]
fn a_field_that_is_hidden_is_no_longer_searched_unless_the_patch_says_so() {
    let token = Field::new("token", FieldType::String);
    assert!(token.searchable);
    let hide = |searchable: Option<bool>| FieldPatch {
        hidden: Some(true),
        searchable,
        ..Default::default()
    };
    let hidden = apply_field(&articles(), &token, &hide(None)).unwrap_or(token.clone());
    assert!(
        hidden.hidden && !hidden.searchable,
        "a hidden key is never guessed by a search"
    );
    let asked = apply_field(&articles(), &token, &hide(Some(true))).unwrap_or(token.clone());
    assert!(
        asked.hidden && asked.searchable,
        "switched on in the same patch"
    );
    let other = FieldPatch {
        required: Some(true),
        ..Default::default()
    };
    assert!(
        apply_field(&articles(), &token, &other).is_ok_and(|f| f.searchable),
        "a patch that does not hide keeps the switch"
    );
}

// The closest test is `a_field_that_is_hidden_is_no_longer_searched_unless_the_patch_says_so` above; it cannot be extended, because its field
// is a short text, which never has the switch, and with a long text of its own it would run over the 50-line limit.
#[test]
fn a_long_text_that_is_no_longer_searched_loses_its_words_switch_and_may_not_ask_for_it() {
    let mut body = Field::new("body", FieldType::Text);
    body.full_text = true;
    let set =
        |searchable: Option<bool>, hidden: Option<bool>, full_text: Option<bool>| FieldPatch {
            searchable,
            hidden,
            full_text,
            ..Default::default()
        };
    let words =
        |old: &Field, p: FieldPatch| apply_field(&articles(), old, &p).ok().map(|f| f.full_text);
    assert_eq!(words(&body, FieldPatch::default()), Some(true), "kept");
    assert_eq!(words(&body, set(Some(false), None, None)), Some(false));
    assert_eq!(words(&body, set(None, Some(true), None)), Some(false));
    let hidden_but_searched = set(Some(true), Some(true), None);
    assert_eq!(words(&body, hidden_but_searched), Some(false));
    // Asked for by name on a field that is not searched, it is refused, and the problem names the switch.
    for (searchable, hidden) in [(false, false), (false, true), (true, true)] {
        let asked = apply_field(
            &articles(),
            &body,
            &set(Some(searchable), Some(hidden), Some(true)),
        );
        let named = asked.err().map(|e| e.field_errors());
        assert!(
            named.is_some_and(|e| e.iter().any(|e| e.field == "full_text")),
            "searchable {searchable}, hidden {hidden}"
        );
    }
    // Searched again, the text stays without the switch until somebody asks for it.
    body.searchable = false;
    body.full_text = false;
    assert_eq!(words(&body, set(Some(true), None, None)), Some(false));
    assert_eq!(words(&body, set(Some(true), None, Some(true))), Some(true));
}
