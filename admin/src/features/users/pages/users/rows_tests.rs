//! Tests of the users table: its columns, the words of a row and the draft a person becomes.

use super::*;

fn person(id: &str, email: &str) -> User {
    User {
        id: id.into(),
        email: Some(email.into()),
        first_name: Some(String::new()),
        last_name: Some(String::new()),
        roles: Some(vec![]),
        status: Some("active".into()),
        last_access: Some(None),
        ..User::default()
    }
}

#[test]
fn names_fall_back_to_the_email() {
    let named = User {
        first_name: Some("Ada".into()),
        last_name: Some("L".into()),
        ..person("u1", "a@b.c")
    };
    assert_eq!(display_name(&named), "Ada L");
    assert_eq!(display_name(&person("u1", "a@b.c")), "a@b.c");
    // The list has an Email column beside the name, so a person with no name reads "No name" there, not the address twice (issue #546
    // review); the title of the person's page still falls back to the address.
    assert_eq!(
        rows(&[person("u1", "a@b.c")], &[], &Reads::default())[0].text[0],
        "No name"
    );
    assert_eq!(rows(&[named], &[], &Reads::default())[0].text[0], "Ada L");
}

#[test]
fn a_user_becomes_an_edit_draft() {
    let user = User {
        roles: Some(vec!["r1".into()]),
        ..person("u1", "a@b.c")
    };
    let d = draft_of(&user);
    assert_eq!(
        (d.id.as_deref(), d.roles.len(), d.status.as_str()),
        (Some("u1"), 1, "active")
    );
    assert!(d.password.is_empty() && !d.invite && d.hidden.is_empty());
    // Issue #1142: what the server left out is known to be hidden, not empty.
    let bare = draft_of(&User {
        last_name: Some("L".into()),
        ..User::default()
    });
    assert_eq!(bare.hidden, ["email", "first_name", "roles", "status"]);
}

#[test]
fn initials_are_the_first_two_letters_of_the_words() {
    assert_eq!(initials_of("Mara Lindqvist"), "ML");
    assert_eq!(initials_of("a@b.c"), "A");
    assert_eq!(initials_of("one two three"), "OT");
}

#[test]
fn roles_show_by_name() {
    let roles = vec![Role {
        id: "r1".into(),
        key: None,
        name: "Editor".into(),
        ..Role::default()
    }];
    let user = User {
        roles: Some(vec!["r1".into(), "x".into()]),
        ..person("u1", "a@b.c")
    };
    assert_eq!(role_names(&user, &roles), ["Editor", "Not shown"]);
}

#[test]
fn the_last_sign_in_says_never_when_there_was_none() {
    assert_eq!(last_access(&person("u1", "a@b.c")), "Never");
    assert_eq!(last_access_full(&person("u1", "a@b.c")), "Never");
    // A sign-in is a moment: the day and the time, as the sessions list writes it (review of issue #109), in the person's zone.
    let signed = User {
        last_access: Some(Some("2026-12-20T08:23:00Z".into())),
        ..person("u1", "a@b.c")
    };
    assert_eq!(last_access(&signed), "20 Dec 2026 at 08:23 UTC");
}

// The closest test is the roles list's own phone test; it cannot be extended because these are the columns of the users list (issue #341).
// A phone stacks each person as a card of labelled lines, so every column shows there too (issue #546 review).
#[test]
fn on_a_phone_every_column_shows_in_the_card() {
    let shown = |phone: bool| -> Vec<String> {
        columns(phone, &Reads::default())
            .into_iter()
            .filter(|c| c.visible)
            .map(|c| c.key)
            .collect()
    };
    let all = ["first_name", "email", "roles", "status", "last_access"];
    assert_eq!(shown(true), all);
    assert_eq!(shown(false), all, "a wider window shows every column");
    assert_eq!(
        columns(true, &Reads::default()).len(),
        5,
        "no column is lost on a phone, only hidden"
    );
}

// Closest test: `on_a_phone_every_column_shows_in_the_card`, whose person reads every field; here a grant is limited to some (issue #1142), and
// the values of a row have to follow the columns.
#[test]
fn a_limited_reader_gets_the_columns_of_the_fields_they_may_read_and_the_same_values() {
    let hidden = User {
        id: "u1".into(),
        ..User::default()
    };
    let shown = |fields: &[&str], user: &User| {
        let reads = Reads::only(fields);
        let keys: Vec<String> = columns(false, &reads).into_iter().map(|c| c.key).collect();
        let row = rows(std::slice::from_ref(user), &[], &reads).remove(0);
        assert_eq!((row.cells.len(), row.text.len()), (keys.len(), keys.len()));
        (keys, row)
    };
    let (keys, row) = shown(&["email", "status"], &person("u1", "a@b.c"));
    assert_eq!(keys, ["email", "status"], "the address says who it is");
    assert_eq!((row.text[0].as_str(), row.details.len()), ("a@b.c", 2));
    let named = User {
        last_name: Some("Lindqvist".into()),
        ..hidden.clone()
    };
    let (keys, row) = shown(&["last_name"], &named);
    assert_eq!(
        (keys, row.text),
        (
            vec!["first_name".to_string()],
            vec!["Lindqvist".to_string()]
        )
    );
    let sorts = |fields: &[&str]| columns(false, &Reads::only(fields))[0].sortable;
    assert!(
        sorts(&["first_name"]) && !sorts(&["last_name"]),
        "the server sorts by the first name"
    );
    // Issue #1759: without the right to read roles nothing of a row is about them, not even in the quick look.
    let no_roles = Reads::default().without("roles");
    let holder = User {
        roles: Some(vec!["r1".into()]),
        ..person("u1", "a@b.c")
    };
    let row_without = rows(&[holder], &[], &no_roles).remove(0);
    let columns_without = columns(false, &no_roles);
    assert!(columns_without.iter().all(|c| c.key != "roles"));
    assert_eq!((columns_without.len(), row_without.cells.len()), (4, 4));
    assert!(row_without.details.iter().all(|(l, _)| l != "Roles"));
    let (keys, row) = shown(&["last_access"], &hidden);
    assert_eq!(
        keys,
        ["first_name", "last_access"],
        "a row is never without a name"
    );
    assert_eq!(row.text[0], "Someone you cannot see");
}

// Closest test: `the_last_sign_in_says_never_when_there_was_none`, which reads English; only a language written from right to left sets the
// time of the panel line apart (issue #1938), and "Never" stays plain.
#[test]
fn in_arabic_the_last_sign_in_line_of_the_panel_is_set_apart_and_never_is_plain() {
    let signed = User {
        last_access: Some(Some("2026-12-20T08:23:00Z".into())),
        ..person("u1", "a@b.c")
    };
    crate::i18n::set_language("ar");
    let line = |u: &User| {
        rows(std::slice::from_ref(u), &[], &Reads::default())[0]
            .details
            .clone()
    };
    let (with, without) = (line(&signed), line(&person("u2", "a@b.c")));
    crate::i18n::set_language("en");
    let last = |d: &[(String, String)]| d.last().map(|(_, v)| v.clone()).unwrap_or_default();
    let text = last(&with);
    assert!(
        text.starts_with('\u{2068}') && text.ends_with('\u{2069}'),
        "{text}"
    );
    assert!(!last(&without).contains('\u{2068}'));
}
