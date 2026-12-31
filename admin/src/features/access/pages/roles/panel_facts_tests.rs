//! Tests of what the side panel of a cell reads and says (issues #432, #1343, #1350).

// Closest tests: those of `words_tests.rs`, which are given the names; these ask where the names come from.
use super::super::level::draft_of;
use super::super::rule::{Cond, Op};
use super::*;
use crate::app::state::{CollectionInfo, FieldInfo};

#[test]
fn the_panel_names_the_fields_of_an_area_and_of_a_collection_in_words() {
    let schema = Schema {
        collections: vec![CollectionInfo::of_text("posts", &["title", "sub_title"])],
        ..Schema::default()
    };
    let mut people = draft_of(&[], &[], "editor", "headla:users", "select");
    people.fields = Some(vec!["email".into(), "first_name".into()]);
    let (facts, said) = Facts::of(&schema, &people, "Editors");
    assert!(facts.fields.contains(&"locked_until".to_string()));
    assert_eq!(said.heading, "Editors: see users");
    assert_eq!(
        said.summary,
        "Editors can see all users, only the fields Email, First name."
    );
    let mut posts = draft_of(&[], &[], "editor", "posts", "select");
    posts.fields = Some(vec!["sub_title".into()]);
    let (_, said) = Facts::of(&schema, &posts, "Editors");
    assert!(
        said.summary.ends_with("only the fields Sub title."),
        "{}",
        said.summary
    );
    // A rule names the field and its fixed value as the rows above it do (issue #1350); a typed text stays as it is.
    let mut choices = FieldInfo::of_kinds("status", "string", &[]);
    choices.choices = vec!["draft".into()];
    choices.choice_texts = vec!["Not ready".into()];
    let mut schema = schema;
    schema.collections[0].fields.push(choices);
    let is = |field: &str, value: &str| Cond {
        field: field.into(),
        op: Op::Is,
        value: Val::Text(value.into()),
    };
    let mut edit = draft_of(&[], &[], "editor", "posts", "update");
    edit.items = Scope::Rule(vec![is("status", "draft"), is("sub_title", "draft")]);
    edit.save = Scope::Rule(vec![is("status", "gone")]);
    let (_, said) = Facts::of(&schema, &edit, "Editors");
    assert_eq!(
        said.summary,
        "Editors can edit posts where Status is “Not ready” and Sub title is “draft”, what they save must match: Status is “gone”."
    );
}

// Closest test: the one above, which builds a `Facts` from a draft; this one asks which saved rules Done refuses.
#[test]
fn done_refuses_only_a_rule_that_compares_a_field_that_cannot_hold_a_person() {
    use super::super::rule::{Cond, Op, Val};
    use super::super::scope::scope_of;
    use crate::app::state::{CollectionInfo, FieldInfo};
    let views = FieldInfo::of_kinds("views", "integer", &["integer"]);
    let schema = Schema {
        collections: vec![CollectionInfo {
            name: "posts".into(),
            fields: vec![views],
            ..Default::default()
        }],
        ..Schema::default()
    };
    let misfit = |scope: Scope| {
        let mut d = draft_of(&[], &[], "editor", "posts", "select");
        d.items = scope;
        Facts::of(&schema, &d, "Editors").0.misfit
    };
    // The simplest saved rule, `{views: {_eq: {_fn: auth.uid}}}`, opens as an owner choice and is judged like a row.
    let saved = serde_json::json!({ "views": { "_eq": { "_fn": "auth.uid" } } });
    assert_eq!(
        misfit(scope_of(&Some(saved))),
        "Views cannot hold a person."
    );
    let row = |op| {
        Scope::Rule(vec![Cond {
            field: "views".into(),
            op,
            value: Val::Me,
        }])
    };
    assert_eq!(misfit(row(Op::Is)), "Views cannot hold a person.");
    // "is empty" keeps the person chosen first but sends `_is_empty`, which main saved.
    assert_eq!(misfit(row(Op::IsEmpty)), "");
}

// Closest test: the one above, which asks which rules Done refuses; this one asks about a JSON field, which takes the person with
// "contains" only (it worked on main).
#[test]
fn done_takes_contains_the_signed_in_person_on_a_json_field() {
    use super::super::rule::{Cond, Op, Val};
    use crate::app::state::{CollectionInfo, FieldInfo};
    let schema = Schema {
        collections: vec![CollectionInfo {
            name: "posts".into(),
            fields: vec![FieldInfo::of_kinds("collaborators", "json", &["json"])],
            ..Default::default()
        }],
        ..Schema::default()
    };
    let misfit = |op| {
        let mut d = draft_of(&[], &[], "editor", "posts", "select");
        d.items = Scope::Rule(vec![Cond {
            field: "collaborators".into(),
            op,
            value: Val::Me,
        }]);
        Facts::of(&schema, &d, "Editors").0.misfit
    };
    assert_eq!(misfit(Op::Contains), "");
    assert_eq!(
        misfit(Op::Is),
        "Collaborators can hold a person only with the condition “contains”."
    );
}

// Closest test: `done_refuses_only_a_rule_that_compares_a_field_that_cannot_hold_a_person` (above), which judges a select; this one asks
// which half of the draft is judged: an add has no `items` question and a select or delete has no `save` question (issue #1427).
#[test]
fn done_judges_only_the_halves_of_the_draft_that_the_privilege_asks() {
    let schema = Schema {
        collections: vec![CollectionInfo {
            name: "posts".into(),
            fields: vec![FieldInfo::of_kinds("views", "integer", &["integer"])],
            ..Default::default()
        }],
        ..Schema::default()
    };
    let unfit_rule = || {
        Scope::Rule(vec![Cond {
            field: "views".into(),
            op: Op::Is,
            value: Val::Me,
        }])
    };
    let misfit = |privilege: &str, items: Scope, save: Scope| {
        let mut d = draft_of(&[], &[], "editor", "posts", privilege);
        (d.items, d.save) = (items, save);
        Facts::of(&schema, &d, "Editors").0.misfit
    };
    let said = "Views cannot hold a person.";
    assert_eq!(misfit("insert", unfit_rule(), Scope::All), "");
    assert_eq!(misfit("insert", Scope::All, unfit_rule()), said);
    assert_eq!(misfit("select", Scope::All, unfit_rule()), "");
    assert_eq!(misfit("delete", Scope::All, unfit_rule()), "");
    assert_eq!(misfit("update", Scope::All, unfit_rule()), said);
    assert_eq!(misfit("select", unfit_rule(), Scope::All), said);
}

/// Posts link to authors with number keys, comments to posts, and an author holds a person in `user_id`.
fn links_schema() -> Schema {
    let link = |name: &str, to: &str| FieldInfo {
        related: Some(to.into()),
        ..FieldInfo::of_kinds(name, "m2o", &["m2o"])
    };
    Schema {
        collections: vec![
            CollectionInfo {
                name: "posts".into(),
                fields: vec![link("author", "authors")],
                ..Default::default()
            },
            CollectionInfo {
                name: "comments".into(),
                id_type: "uuid7".into(),
                fields: vec![link("post", "posts")],
                ..Default::default()
            },
            CollectionInfo {
                name: "authors".into(),
                id_type: "number".into(),
                fields: vec![FieldInfo::of_kinds("user_id", "uuid", &["uuid"])],
                ..Default::default()
            },
        ],
        ..Schema::default()
    }
}

// Closest test: `done_refuses_only_a_rule_that_compares_a_field_that_cannot_hold_a_person` (above); this one uses a link to number keys
// and asks for the words of the whole path and for the field the row's picker adds (issue #1427).
#[test]
fn a_link_to_number_keys_is_named_in_words_and_its_field_is_chosen_in_the_row() {
    let schema = links_schema();
    let mut d = draft_of(&[], &[], "editor", "posts", "select");
    d.items = Scope::Rule(vec![Cond {
        field: "author".into(),
        op: Op::Is,
        value: Val::Me,
    }]);
    let (facts, _) = Facts::of(&schema, &d, "Editors");
    assert_eq!(
        facts.misfit,
        "Author cannot hold a person. Use Author's User."
    );
    let (fields, labels) = facts.rule_choices();
    assert_eq!(fields, ["author", "author.user_id"]);
    assert!(labels.contains(&("author.user_id".to_string(), "Author's User".to_string())));
    // The note of a saved path through a link names every step in words, not its key.
    let mut d = draft_of(&[], &[], "editor", "comments", "select");
    d.items = Scope::Rule(vec![Cond {
        field: "post.author".into(),
        op: Op::Is,
        value: Val::Me,
    }]);
    let (facts, _) = Facts::of(&schema, &d, "Editors");
    assert_eq!(
        facts.misfit,
        "Post's Author cannot hold a person. Use Post's Author's User."
    );
    // Once the field behind the link is picked, no row names the link any more, but the picked path keeps its words (issue #1495).
    for (collection, picked, words) in [
        ("comments", "post.author.user_id", "Post's Author's User"),
        ("posts", "author.user_id", "Author's User"),
    ] {
        let mut d = draft_of(&[], &[], "editor", collection, "select");
        d.items = Scope::Rule(vec![Cond {
            field: picked.into(),
            op: Op::Is,
            value: Val::Me,
        }]);
        let (facts, said) = Facts::of(&schema, &d, "Editors");
        let (fields, labels) = facts.rule_choices();
        assert!(fields.contains(&picked.to_string()), "{fields:?}");
        assert!(labels.contains(&(picked.to_string(), words.to_string())));
        assert!(!said.waiting, "{}", facts.hint);
        assert!(said.summary.contains(words), "{}", said.summary);
        assert!(!said.summary.contains(picked), "{}", said.summary);
    }
}

// Closest test: `a_link_to_number_keys_is_named_in_words_and_its_field_is_chosen_in_the_row` (above); it cannot be extended, because it
// would pass the 50-line limit of a function, and this one needs a schema without the linked collection (issue #1495).
#[test]
fn a_picked_path_into_a_collection_the_schema_does_not_hold_keeps_its_words() {
    let mut schema = links_schema();
    schema.collections.retain(|c| c.name != "authors");
    let mut d = draft_of(&[], &[], "editor", "posts", "select");
    d.items = Scope::Rule(vec![Cond {
        field: "author.email".into(),
        op: Op::Is,
        value: Val::Text("a".into()),
    }]);
    let (facts, said) = Facts::of(&schema, &d, "Editors");
    let (fields, labels) = facts.rule_choices();
    assert!(fields.contains(&"author.email".to_string()), "{fields:?}");
    let words = labels
        .iter()
        .find(|(k, _)| k == "author.email")
        .map(|(_, w)| w.as_str());
    assert_eq!(words, Some("Author's Email"));
    assert!(!said.summary.contains("author.email"), "{}", said.summary);
}

// The closest test is `a_picked_path_into_a_collection_the_schema_does_not_hold_keeps_its_words`; it cannot be extended, because it reads
// English, where a name has no marks, and it has an owner to offer (issue #1324).
#[test]
fn the_panel_sets_the_names_of_the_project_apart_in_arabic() {
    let schema = links_schema();
    let d = draft_of(&[], &[], "editor", "posts", "select");
    // A collection with a field that can hold a person says what an owner is.
    let (offers, _) = Facts::of(&schema, &d, "Editors");
    assert_eq!(offers.owner_help(), t!("access-panel-owner-help"));
    crate::i18n::set_language("ar");
    let none = Facts {
        title: "Posts".into(),
        ..Facts::default()
    };
    let help = none.owner_help();
    let (_, said) = Facts::of(&schema, &d, "Editors");
    crate::i18n::set_language("en");
    assert_eq!(help.matches("\u{2068}Posts\u{2069}").count(), 2, "{help}");
    assert_eq!(help.matches("Posts").count(), 2, "{help}");
    for words in [said.heading, said.summary] {
        assert!(words.contains("\u{2068}posts\u{2069}"), "{words}");
    }
}
