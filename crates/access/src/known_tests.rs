//! A refused write names only fields the caller may read or write (issue #1428): what each kind of refusal says then.

use super::*;
use crate::columns::column_forbidden;
use crate::decide::tests::grant;
use headla_core::error::reason;

/// Notes, whose `title` a visitor may read, whose `body` they may write in a new note, whose `mark` in a change, and whose `code` and
/// `rank` they may not know of. An editor reads every column, a writer changes every column, and a guest is refused the read of any.
async fn notes() -> (Access, Collection) {
    let names = ["id", "title", "body", "mark", "code", "rank"];
    let c = Collection {
        collection: "notes".into(),
        fields: names
            .iter()
            .map(|n| Field::new(n, FieldType::String))
            .collect(),
        ..Default::default()
    };
    let limited = |privilege: &str, column: &str| {
        let mut g = grant(ANON_ROLE, "notes", privilege, "allow");
        g.columns = Some(vec![column.into()]);
        g
    };
    let snap = Snapshot {
        collections: vec![c.clone()],
        grants: vec![
            limited("select", "title"),
            limited("insert", "body"),
            limited("update", "mark"),
            // The right to remove notes says nothing of their fields.
            grant(ANON_ROLE, "notes", "delete", "allow"),
            grant("editor", "notes", "select", "allow"),
            grant("writer", "notes", "update", "allow"),
            grant("guest", "notes", "select", "allow"),
            grant("guest", "notes", "select", "deny"),
        ],
        user_roles: [("e", "editor"), ("w", "writer"), ("g", "guest")]
            .map(|(user, role)| UserRole {
                user_id: user.into(),
                role_id: role.into(),
            })
            .into(),
        ..Default::default()
    };
    (Access::build(snap).await.expect("the engine is built"), c)
}

fn bad(field: &str) -> FieldError {
    FieldError::because(field, format!("{field} is wrong"), reason::REQUIRED)
}

fn hidden(shown: ApiError, fields: &str) -> ApiError {
    let reason = format!("Not valid in \"notes\", in fields hidden from the caller: {fields}.");
    ApiError::unseen::<()>(shown, reason).unwrap_err()
}

// The closest test is `a_write_is_told_of_a_refused_column_only_when_the_caller_may_read_it` (`columns_tests.rs`): it is about a column the
// request names, and this one about the errors of a write that was let through, for each kind of error.
#[tokio::test]
async fn a_refusal_names_a_field_only_to_who_may_read_or_write_it() {
    let (access, c) = notes().await;
    let anon = Caller::anon();
    let taken = |key: &str| ApiError::not_unique(format!("Value for field \"{key}\" is taken."));
    let person = |key: &str| {
        ApiError::InvalidForeignKey(format!("Invalid value \"x\" for field \"{key}\"."))
    };
    let not_valid = ApiError::failed_validation(NOT_VALID);
    let no_item = ApiError::InvalidForeignKey(NO_ITEM.into());
    let link = |field: &str| ApiError::UnknownReference(bad(field));
    for (refused, shown, fields) in [
        (
            ApiError::Invalid(vec![bad("code")]),
            &not_valid,
            "\"code\" (REQUIRED)",
        ),
        (
            ApiError::Invalid(vec![bad("code"), bad("title"), bad("rank")]),
            &ApiError::Invalid(vec![bad("title")]),
            "\"code\" (REQUIRED), \"rank\" (REQUIRED)",
        ),
        (
            ApiError::duplicate("code", "taken"),
            &ApiError::not_unique(TAKEN),
            "\"code\" (DUPLICATE_VALUE)",
        ),
        (
            taken("title, code"),
            &ApiError::not_unique(TAKEN),
            "\"code\"",
        ),
        (link("code"), &no_item, "\"code\" (REQUIRED)"),
        (person("rank"), &no_item, "\"rank\""),
    ] {
        let told = only_known(&access, &c, &anon, refused.clone());
        assert_eq!(told, hidden(shown.clone(), fields), "{refused:?}");
        for who in [access.caller_for("e"), Caller::system(None)] {
            assert_eq!(only_known(&access, &c, &who, refused.clone()), refused);
        }
    }
    // What names only fields the caller may read, write in a new item or change is said as it is, and so is what names none.
    for said in [
        ApiError::Invalid(vec![bad("title"), bad("body"), bad("mark"), bad("id")]),
        ApiError::duplicate("body", "taken"),
        taken("title, mark"),
        person("mark"),
        link("title"),
        ApiError::forbidden(),
        ApiError::ForbiddenBecause("code".into()),
    ] {
        assert_eq!(only_known(&access, &c, &anon, said.clone()), said);
    }
}

// Issue #1524. The closest test is the one above: its caller sent the values, and knows of a field they may only write. It cannot be extended:
// its cases say what `only_known` answers, and here the same refusals are answered otherwise.
#[tokio::test]
async fn a_refusal_of_saved_values_names_a_field_only_to_who_may_read_it() {
    let (access, c) = notes().await;
    let told = |who: &Caller, refused: &ApiError| {
        only_seen::<()>(&access, &c, who, Err(refused.clone())).unwrap_err()
    };
    let anon = Caller::anon();
    let link = |field: &str| ApiError::UnknownReference(bad(field));
    let person = ApiError::InvalidForeignKey("Invalid value \"x\" for field \"mark\".".into());
    let no_item = ApiError::InvalidForeignKey(NO_ITEM.into());
    let two = ApiError::Invalid(vec![bad("title"), bad("body")]);
    let of_title = ApiError::Invalid(vec![bad("title")]);
    for (refused, shown, fields) in [
        (link("mark"), &no_item, "\"mark\" (REQUIRED)"),
        (person, &no_item, "\"mark\""),
        (two.clone(), &of_title, "\"body\" (REQUIRED)"),
    ] {
        let hidden = hidden(shown.clone(), fields);
        assert_eq!(told(&anon, &refused), hidden, "{refused:?}");
        assert_eq!(told(&access.caller_for("e"), &refused), refused);
    }
    // What `only_known` left out before stays in the log.
    let before = ApiError::unseen::<()>(two, "\"code\" is hidden.").unwrap_err();
    let reason = "\"code\" is hidden. Not valid in \"notes\", in fields hidden from the caller: \"body\" (REQUIRED).";
    let both = ApiError::unseen::<()>(of_title, reason).unwrap_err();
    assert_eq!(told(&anon, &before), both);
    let missing = ApiError::unseen::<()>(ApiError::Forbidden, "why").unwrap_err();
    for said in [link("title"), ApiError::forbidden(), missing] {
        assert_eq!(told(&anon, &said), said);
    }
    assert_eq!(only_seen(&access, &c, &anon, Ok(7)), Ok(7));
}

// Issue #1524. The closest test is the one above. It cannot be extended: it is near the length limit, and its refusals name fields the
// collection has, so who may read them is told.
#[tokio::test]
async fn a_refusal_of_a_saved_field_that_was_deleted_names_it_to_nobody() {
    let (access, c) = notes().await;
    let why = "Field \"old\" doesn't exist in collection \"notes\".";
    let general = ApiError::invalid_payload("This item can't be saved: a saved value belongs to a field that was changed or deleted since. Ask an administrator.");
    // Who may have hidden fields gets the answer of a hidden one.
    let hidden = ApiError::Forbidden;
    for (who, shown) in [
        (Caller::anon(), &hidden),
        (access.caller_for("g"), &hidden),
        (access.caller_for("e"), &general),
        (access.caller_for("w"), &general),
        (Caller::system(None), &general),
    ] {
        let told = only_seen::<()>(&access, &c, &who, Err(ApiError::invalid_payload(why)));
        assert_eq!(told, ApiError::gone(shown.clone(), why), "{shown:?}");
    }
}

// Issue #1568. The closest test is the first one above: it says what one caller is told of a refusal, and here no caller is asked.
#[tokio::test]
async fn the_fields_a_refusal_speaks_of_are_those_it_names_in_any_way() {
    let (_, c) = notes().await;
    let taken = ApiError::not_unique("Value for field \"title, code\" is taken.");
    let person = ApiError::InvalidForeignKey("Invalid value \"x\" for field \"rank\".".into());
    let two = ApiError::Invalid(vec![bad("title"), bad("other.code")]);
    let part = ApiError::unseen::<()>(ApiError::Invalid(vec![bad("title")]), "\"code\" is hidden.");
    // The collection of a link can have the key of a field here.
    let link = FieldError::new("code", "There is no item 7 in \"title\" to link.");
    for (refused, fields) in [
        (ApiError::UnknownReference(link), vec!["code"]),
        (two, vec!["title", "other.code"]),
        (ApiError::duplicate("code", "taken"), vec!["code"]),
        (taken, vec!["title", "code"]),
        (person, vec!["rank"]),
        (column_forbidden("mark", "notes"), vec!["mark"]),
        // Only the shown part is kept, so only its fields count.
        (part.unwrap_err(), vec!["title"]),
        // A plain word is no name of a field here.
        (ApiError::conflict("The title and the body."), vec![]),
        (ApiError::forbidden(), vec![]),
    ] {
        assert_eq!(fields_named(&c, &refused), fields, "{refused:?}");
    }
}
