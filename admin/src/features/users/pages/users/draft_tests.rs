//! Tests of the draft of a person when somebody else changes that person meanwhile (issue #1257).
//!
//! The closest test is `a_change_names_only_the_fields_that_differ_from_the_stored_person` (`actions.rs`), whose stored person never
//! changes; that file would pass 300 lines with these.

use super::*;

fn list(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|r| r.to_string()).collect()
}

fn person() -> User {
    User {
        id: "u1".into(),
        email: Some("a@b.c".into()),
        first_name: Some("Ada".into()),
        last_name: Some("Berg".into()),
        roles: Some(list(&["editor", "author"])),
        status: Some("active".into()),
        ..User::default()
    }
}

/// The same person after somebody else changed every field.
fn changed() -> User {
    User {
        email: Some("n@b.c".into()),
        first_name: Some("Eva".into()),
        last_name: Some("Lund".into()),
        roles: Some(list(&["author", "desk"])),
        status: Some("suspended".into()),
        ..person()
    }
}

#[test]
fn a_field_nobody_touched_follows_the_stored_person_and_an_edit_stays() {
    let start = draft_of(&person());
    assert!(start.read_again(&person()).is_none(), "nothing changed");
    // Compared whole, so a field that is not named here fails too.
    let after = |edit: fn(&mut UserDraft)| {
        let mut d = start.clone();
        edit(&mut d);
        d.read_again(&changed()).unwrap_or_default()
    };
    let want = |edit: fn(&mut UserDraft)| {
        let mut d = draft_of(&changed());
        edit(&mut d);
        d
    };
    let edits: [fn(&mut UserDraft); 6] = [
        |_| (),
        |d| d.email = "mine@b.c".into(),
        |d| d.first.clear(),
        |d| d.last = "Mine".into(),
        |d| d.password = "a long enough password".into(),
        |d| d.status = "archived".into(),
    ];
    for (n, edit) in edits.into_iter().enumerate() {
        assert!(after(edit) == want(edit), "edit {n}");
    }
}

#[test]
fn a_role_somebody_else_gave_or_took_away_stays_so() {
    let start = draft_of(&person());
    let after = |ticked: &[&str]| {
        let d = UserDraft {
            roles: list(ticked),
            ..start.clone()
        };
        d.read_again(&changed()).unwrap_or_default().roles
    };
    // Stored now: `editor` was taken away and `desk` given.
    assert_eq!(after(&["editor", "author"]), ["author", "desk"]);
    assert_eq!(after(&["editor"]), ["desk"], "`author` was unticked here");
    assert_eq!(
        after(&["editor", "author", "extra"]),
        ["author", "desk", "extra"]
    );
    assert_eq!(
        after(&["editor", "author", "desk"]),
        ["author", "desk"],
        "ticked on both sides"
    );
}

#[test]
fn a_saved_draft_goes_on_from_the_answer() {
    let sent = UserDraft {
        email: "New@B.C".into(),
        password: "a long enough password".into(),
        ..draft_of(&person())
    };
    let answer = User {
        email: Some("new@b.c".into()),
        ..person()
    };
    assert!(
        sent.over(&sent, &answer) == draft_of(&answer),
        "the address as stored, and no password that would be sent again"
    );
    // Typed while the save was on its way.
    let typed = UserDraft {
        last: "Bergs".into(),
        ..sent.clone()
    };
    let next = typed.over(&sent, &answer);
    assert_eq!(
        (next.last.as_str(), next.email.as_str()),
        ("Bergs", "new@b.c")
    );
}

#[test]
fn another_person_starts_a_new_draft() {
    let mine = UserDraft {
        last: "Mine".into(),
        ..draft_of(&person())
    };
    let other = User {
        id: "u2".into(),
        ..person()
    };
    assert!(mine.read_again(&other) == Some(draft_of(&other)));
}
