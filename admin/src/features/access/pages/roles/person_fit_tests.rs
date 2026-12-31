//! Which fields a rule may compare with the signed-in person (issue #1343): the choice for each kind of field, a link to number keys
//! that names the field behind it, and the words beside a saved rule that does not fit.

use super::super::rule::{Cond, Op};
use super::*;
use crate::app::state::FieldInfo;

fn field(name: &str, kind: &str) -> FieldInfo {
    FieldInfo::of_kinds(name, kind, &[kind])
}

fn link(name: &str, to: &str) -> FieldInfo {
    FieldInfo {
        related: Some(to.into()),
        ..field(name, "m2o")
    }
}

/// The collections of the test: `authors` has number keys and a uuid `user_id`; `teams` has uuid keys.
fn related(name: &str) -> Option<(String, Vec<FieldInfo>)> {
    match name {
        "authors" => Some(("number".into(), vec![field("user_id", "uuid")])),
        "teams" => Some(("uuid7".into(), vec![])),
        "notes" => Some(("text".into(), vec![])),
        _ => None,
    }
}

fn fit(f: FieldInfo) -> Option<Fit> {
    let name = f.field.clone();
    fit_of(&name, &[f], &related)
}

// The closest test is `only_a_field_that_can_hold_a_person_is_offered_as_the_owner` (owner_tests.rs). It answers for the owner picker,
// which offers a narrower set (a link to a collection of uuid keys is not offered there), so the answer for each kind is new.
#[test]
fn the_choice_is_there_for_text_uuid_and_links_to_uuid_keys_and_for_nothing_else() {
    assert_eq!(fit(field("title", "string")), Some(Fit::Holds));
    assert_eq!(fit(field("body", "text")), Some(Fit::Holds));
    assert_eq!(fit(field("ref", "uuid")), Some(Fit::Holds));
    assert_eq!(fit(link("team", "teams")), Some(Fit::Holds));
    assert_eq!(fit(link("owner", "users")), Some(Fit::Holds));
    // Text keys hold a person too: a collection with text keys, and a link whose key the server names as text (issue #1427).
    assert_eq!(fit(link("note", "notes")), Some(Fit::Holds));
    let text_key = FieldInfo {
        related_key: headla_core::model::id_types::KeyKind::named("text"),
        ..link("ghost", "ghosts")
    };
    assert_eq!(fit(text_key), Some(Fit::Holds));
    for kind in ["integer", "float", "boolean", "dateTime"] {
        assert_eq!(fit(field("x", kind)), Some(Fit::Cannot), "{kind}");
    }
    // A link to a collection the schema does not know says nothing: the server still judges it.
    assert_eq!(fit(link("ghost", "ghosts")), None);
    // The server's own word for the key wins over the collection: a link to uuid keys of a collection not in the schema holds a person.
    let known = FieldInfo {
        related_key: headla_core::model::id_types::KeyKind::named("uuid"),
        ..link("ghost", "ghosts")
    };
    assert_eq!(fit(known), Some(Fit::Holds));
    assert_eq!(fit_of("missing", &[], &related), None);
}

#[test]
fn a_link_to_number_keys_names_the_field_behind_it() {
    let author = link("author", "authors");
    assert_eq!(
        fit(author.clone()),
        Some(Fit::Use("Author's User".into(), "author.user_id".into()))
    );
    // A saved path through the link is judged by its last field.
    assert_eq!(
        fit_of("author.user_id", &[author], &related),
        Some(Fit::Holds)
    );
}

#[test]
fn the_words_beside_a_row_say_what_cannot_hold_a_person_and_what_to_use() {
    assert_eq!(note("Views", &Fit::Holds), None);
    assert_eq!(
        note("Views", &Fit::Cannot).as_deref(),
        Some("Views cannot hold a person.")
    );
    assert_eq!(
        note(
            "Author",
            &Fit::Use("Author's User".into(), "author.user_id".into())
        )
        .as_deref(),
        Some("Author cannot hold a person. Use Author's User.")
    );
}

#[test]
fn only_fields_that_cannot_hold_a_person_are_listed_as_unfit() {
    let fields = vec![field("title", "string"), field("views", "integer")];
    let all = unfit(
        &fields,
        &related,
        &["title".into(), "views".into(), "gone".into()],
        &|k| k.to_uppercase(),
    );
    assert_eq!(
        all,
        vec![(
            "views".to_string(),
            "VIEWS cannot hold a person.".to_string()
        )]
    );
}

// Closest test: `the_choice_is_there_for_text_uuid_and_links_to_uuid_keys_and_for_nothing_else` (above) answers per kind of field; this one
// adds the operator, which only a JSON field needs: the server takes "contains the signed-in person" there (`{_contains: {_fn: auth.uid}}`).
#[test]
fn a_json_field_takes_the_person_only_with_contains() {
    assert_eq!(fit(field("collaborators", "json")), Some(Fit::ContainsOnly));
    let unfit = vec![(
        "collaborators".to_string(),
        "Collaborators cannot hold a person.".to_string(),
    )];
    let only = vec!["collaborators".to_string()];
    assert_eq!(blocked(&unfit, &only, "collaborators", Op::Contains), None);
    for op in [Op::Is, Op::IsNot, Op::Before] {
        assert!(blocked(&unfit, &only, "collaborators", op).is_some());
    }
    // A field that cannot hold a person with any word stays blocked for contains too.
    let views = vec![(
        "views".to_string(),
        "Views cannot hold a person.".to_string(),
    )];
    assert!(blocked(&views, &only, "views", Op::Contains).is_some());
    assert_eq!(blocked(&unfit, &only, "title", Op::Is), None);
}

// Closest test: `a_json_field_takes_the_person_only_with_contains` (above); this one asks for the words beside the row, which name the
// condition "contains" instead of saying the field cannot hold a person at all (issue #1427).
#[test]
fn a_json_field_says_it_takes_the_person_with_contains() {
    let tags = field("tags", "json");
    let words = unfit(
        std::slice::from_ref(&tags),
        &related,
        &["tags".into()],
        &|k| k.to_uppercase(),
    );
    assert_eq!(
        words,
        vec![(
            "tags".to_string(),
            "TAGS can hold a person only with the condition “contains”.".to_string()
        )]
    );
    assert_eq!(
        contains_only(&[tags], &related, &["tags".into()]),
        vec!["tags".to_string()]
    );
}

// Closest test: `a_link_to_number_keys_names_the_field_behind_it` (above), which names what to use; this one asks for the list of the
// paths the row's field picker offers for it (issue #1427).
#[test]
fn the_field_behind_a_link_to_number_keys_is_offered_as_a_field_of_the_row() {
    let fields = vec![link("author", "authors"), field("title", "string")];
    let all = reach(
        &fields,
        &related,
        &["author".into(), "title".into(), "author".into()],
    );
    assert_eq!(
        all,
        vec![("author.user_id".to_string(), "Author's User".to_string())]
    );
}

#[test]
fn the_fields_compared_with_the_person_come_with_their_condition() {
    let row = |field: &str, op, value| Cond {
        field: field.into(),
        op,
        value,
    };
    let scope = Scope::Rule(vec![
        row("tags", Op::Contains, Val::Me),
        row("views", Op::IsEmpty, Val::Me),
        row("title", Op::Is, Val::Text("x".into())),
    ]);
    assert_eq!(compared(&scope), vec![("tags".to_string(), Op::Contains)]);
    assert_eq!(
        compared(&Scope::Own(" author ".into())),
        vec![("author".to_string(), Op::Is)]
    );
}

// Closest test: `a_link_to_number_keys_names_the_field_behind_it` (above), which judges a path by its last field; this one asks for the
// steps before it: the field behind the last link is named by its whole path.
#[test]
fn the_field_to_use_keeps_the_steps_before_the_last_link() {
    let post = FieldInfo {
        related: Some("posts".into()),
        ..field("post", "m2o")
    };
    let posts = |name: &str| match name {
        "posts" => Some(("number".to_string(), vec![link("author", "authors")])),
        other => related(other),
    };
    assert_eq!(
        fit_of("post.author", &[post], &posts),
        Some(Fit::Use(
            "Post's Author's User".into(),
            "post.author.user_id".into()
        ))
    );
}
