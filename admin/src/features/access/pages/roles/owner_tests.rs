//! Who owns an item: the fields that can hold a person, the picker of the owner and a saved owner it does not offer. The tests were
//! moved here from `scope_tests.rs` with the owner logic (issue #432).

use super::*;
use crate::app::state::FieldInfo;

fn field(name: &str, kind: &str, kinds: &[&str]) -> FieldInfo {
    FieldInfo::of_kinds(name, kind, kinds)
}

fn link(name: &str, kind: &str, to: &str) -> FieldInfo {
    FieldInfo {
        related: Some(to.into()),
        ..field(name, kind, &[kind])
    }
}

fn paths(choices: Vec<OwnerChoice>) -> Vec<String> {
    choices.into_iter().map(|c| c.path).collect()
}

// The closest test is `another_answer_keeps_what_was_made_for_it_and_offers_a_start_otherwise`, which takes names only. Choosing the
// owner needs the kind of each field (a link to users, a text, a uuid, a number, a link to another collection), so this test is new.
#[test]
fn only_a_field_that_can_hold_a_person_is_offered_as_the_owner() {
    // Fields the server fills with the signed-in person, links to the users (one-to-one, too) and the user control hold a person.
    assert!(can_hold_person(&field(
        "created_by",
        "string",
        &["user-created"]
    )));
    assert!(can_hold_person(&field(
        "edited_by",
        "uuid",
        &["user-updated"]
    )));
    assert!(can_hold_person(&link("owner_user", "m2o", "users")));
    assert!(can_hold_person(&link("account", "o2o", "users")));
    let mut picked = field("owner", "string", &[]);
    picked.control = "user".into();
    assert!(can_hold_person(&picked));
    // A uuid that is not the item's own id can hold a person's id (`authors.user_id`).
    assert!(can_hold_person(&field("ref", "uuid", &[])));
    // Issue #432: the item's own id, and plain text (a title, a body, a name) never hold the signed-in person.
    let mut id = field("id", "uuid", &[]);
    id.primary = true;
    assert!(!can_hold_person(&id));
    assert!(!can_hold_person(&field("owner", "string", &[])));
    assert!(!can_hold_person(&field("body", "text", &[])));
    assert!(!can_hold_person(&field("views", "integer", &[])));
    assert!(!can_hold_person(&field("published", "boolean", &[])));
    // A link to another collection (`author` links to `authors`) cannot hold the person, even when it is named like an owner.
    assert!(!can_hold_person(&link("author", "m2o", "authors")));
    assert!(!can_hold_person(&link("profile", "o2o", "authors")));
    // A field with fixed words (a status) holds one of its words, never an id.
    let mut status = field("status", "uuid", &[]);
    status.choices = vec!["draft".into()];
    assert!(!can_hold_person(&status));
    let all = [
        id,
        field("title", "string", &[]),
        field("views", "integer", &[]),
        link("author", "m2o", "authors"),
    ];
    let offered = paths(owner_choices(&all, &|_: &str| Vec::<FieldInfo>::new()));
    assert!(offered.is_empty(), "{offered:?}");
    // The owner is guessed by name among them; with none, the person picks the field that reaches them.
    assert_eq!(guess_owner(&offered), "");
}

// The closest test is `only_a_field_that_can_hold_a_person_is_offered_as_the_owner`, which lists names. The picker needs the fields of
// the collection a link points at (one link deep), the words of each field and the choices of a fixed field, so this test is new.
#[test]
fn the_picker_offers_own_fields_and_the_fields_of_a_linked_item() {
    let mut id = field("id", "uuid", &[]);
    id.primary = true;
    // `user_id` has no label: its words are its key without the `_id` ending, as on a database seeded before the label (issue #432).
    let authors = vec![
        id,
        field("name", "string", &[]),
        field("views", "integer", &[]),
        field("user_id", "uuid", &[]),
    ];
    let mut status = field("status", "string", &[]);
    status.choices = vec!["draft".into()];
    let articles = [
        field("title", "string", &[]),
        status,
        link("author", "m2o", "authors"),
        // Issue #432: a one-to-one link counts like a many-to-one, to the users and to another collection.
        link("profile", "o2o", "authors"),
        link("owner_user", "m2o", "users"),
        link("reviewer", "o2o", "users"),
    ];
    let related = |name: &str| {
        if name == "authors" {
            authors.clone()
        } else {
            vec![]
        }
    };
    let got: Vec<(String, String)> = owner_choices(&articles, &related)
        .into_iter()
        .map(|c| (c.path, c.label))
        .collect();
    let want = [
        ("owner_user", "Owner user"),
        ("reviewer", "Reviewer"),
        ("author.user_id", "Author's User"),
        ("profile.user_id", "Profile's User"),
    ];
    assert_eq!(got, want.map(|(p, l)| (p.to_string(), l.to_string())));
}

/// `articles` links to `authors`, which links to `profiles`: owners one and two links deep, and a title.
fn deep_schema() -> (Vec<FieldInfo>, impl Fn(&str) -> Vec<FieldInfo>) {
    let authors = vec![
        field("user_id", "uuid", &[]),
        link("profile", "m2o", "profiles"),
    ];
    let profiles = vec![field("account_id", "uuid", &[])];
    let articles = vec![
        field("title", "string", &[]),
        link("author", "m2o", "authors"),
    ];
    let related = move |name: &str| match name {
        "authors" => authors.clone(),
        "profiles" => profiles.clone(),
        _ => vec![],
    };
    (articles, related)
}

// The closest test was `a_saved_owner_that_cannot_hold_a_person_is_asked_again_as_a_rule` (of `fit`), which this replaces: issue #432
// keeps a saved owner the picker does not offer, so the helper of the panel is tested with the draft and the schema it reads.
#[test]
fn a_saved_owner_the_picker_does_not_offer_is_kept_as_a_choice_of_its_own() {
    let (articles, related) = deep_schema();
    let answer = |items: &str, save: &str, fields: Option<&[FieldInfo]>| {
        let (items, save) = (Scope::Own(items.into()), Scope::Own(save.into()));
        let (choices, words) = owners_for(fields, &related, &items, &save);
        (paths(choices), words)
    };
    // An offered owner is named by its words in the sentence.
    let (offered, words) = answer("author.user_id", "", Some(&articles));
    assert_eq!(offered, ["author.user_id"]);
    assert_eq!(words, "Author's User");
    // A path two links deep is never offered, but a saved one stays, named by the words of each link. A kept owner the schema says
    // cannot hold a person (`title`, saved by an older picker) says so in its words, so the person sees the rule never matches them.
    let (items, save) = (
        Scope::Own("author.profile.account_id".into()),
        Scope::Own("title".into()),
    );
    let (choices, words) = owners_for(Some(&articles), &related, &items, &save);
    let got: Vec<(&str, &str)> = choices
        .iter()
        .map(|c| (c.path.as_str(), c.label.as_str()))
        .collect();
    let kept = [
        ("author.profile.account_id", "Author's Profile's Account"),
        ("title", "Title (cannot say who owns an item)"),
    ];
    assert_eq!(
        got,
        [[("author.user_id", "Author's User")].as_slice(), &kept].concat()
    );
    assert_eq!(words, "Author's Profile's Account");
    // Only the fields the picker offers count as owners: they decide whether the collection has any, and the guess is made among
    // them, never among the kept paths (a text field named `user`).
    assert_eq!(offered_paths(&choices), ["author.user_id"]);
    let user = vec![field("user", "string", &[])];
    let (kept, _) = owners_for(
        Some(&user),
        &related,
        &Scope::Own("user".into()),
        &Scope::All,
    );
    assert!(offered_paths(&kept).is_empty(), "{kept:?}");
    assert_eq!(guess_owner(&offered_paths(&kept)), "");
    // While the schema is loading nothing is offered, and the saved owners stay, named from their keys.
    let (offered, words) = answer("author.user_id", "author.user_id", None);
    assert_eq!(offered, ["author.user_id"]);
    assert_eq!(words, "Author's User");
    // An owner not chosen yet adds nothing and has no words; neither has an answer that is not "only their own".
    assert_eq!(
        answer("", "", Some(&articles)),
        (vec!["author.user_id".to_string()], String::new())
    );
    let (choices, words) = owners_for(Some(&articles), &related, &Scope::All, &Scope::All);
    assert_eq!(
        (paths(choices), words),
        (vec!["author.user_id".to_string()], String::new())
    );
}
