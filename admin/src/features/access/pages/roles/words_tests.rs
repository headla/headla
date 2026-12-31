//! The note under Some and the sentence at the bottom of the side panel.

use super::super::preset::{Fill, Preset};
use super::super::rule::{Cond, Op, Val};
use super::*;

fn draft(privilege: &str) -> CellDraft {
    CellDraft {
        collection: "articles".into(),
        privilege: privilege.into(),
        items: Scope::All,
        fields: None,
        save: Scope::All,
        presets: vec![],
        policy: None,
        name: String::new(),
        error: Default::default(),
    }
}

fn published() -> Scope {
    Scope::Rule(vec![Cond {
        field: "status".into(),
        op: Op::IsNot,
        value: Val::Text("published".into()),
    }])
}

#[test]
fn the_note_says_which_items_how_many_fields_and_whether_saving_is_limited() {
    let mut own = draft("delete");
    own.items = Scope::Own("author".into());
    assert_eq!(note(&own), "their own");
    let mut rule = draft("update");
    rule.items = published();
    assert_eq!(note(&rule), "when status is not “published”");
    let mut fields = draft("select");
    fields.fields = Some(vec!["name".into(), "avatar".into()]);
    assert_eq!(note(&fields), "2 fields");
    fields.fields = Some(vec!["name".into()]);
    assert_eq!(note(&fields), "1 field");
    let mut both = draft("update");
    both.items = Scope::Own("author".into());
    both.fields = Some(vec!["title".into()]);
    both.save = published();
    assert_eq!(note(&both), "their own · 1 field · with limits");
}

// The closest test is `the_note_says_which_items_how_many_fields_and_whether_saving_is_limited`; it cannot be extended because the full note and
// the few words that fit in a cell are two texts, and this is the second (design review of issue #106).
#[test]
fn a_cell_says_a_few_words_that_fit_while_the_tooltip_says_it_all() {
    let mut own = draft("update");
    own.items = Scope::Own("author".into());
    own.fields = Some(vec!["title".into()]);
    assert_eq!(short_note(&own), "own items");
    assert_eq!(note(&own), "their own · 1 field");
    let mut rule = draft("update");
    rule.items = published();
    assert_eq!(short_note(&rule), "by rule");
    let mut fields = draft("select");
    fields.fields = Some(vec!["a".into(), "b".into(), "c".into()]);
    assert_eq!(short_note(&fields), "some fields");
    let mut limited = draft("insert");
    limited.save = published();
    assert_eq!(short_note(&limited), "with limits");
    // None of them is longer than a cell can hold.
    for d in [&own, &rule, &fields, &limited] {
        assert!(short_note(d).chars().count() <= 14, "{}", short_note(d));
    }
}

#[test]
fn a_note_leaves_out_what_the_privilege_does_not_ask() {
    let mut add = draft("insert");
    add.items = Scope::Own("author".into());
    add.save = published();
    assert_eq!(note(&add), "with limits", "an add has no items to name");
    let mut delete = draft("delete");
    delete.fields = Some(vec!["a".into()]);
    assert_eq!(
        note(&delete),
        "custom rule",
        "a delete takes the whole item"
    );
    let mut custom = draft("select");
    custom.items = Scope::Custom("{}".into());
    assert_eq!(note(&custom), "custom rule");
}

#[test]
fn the_sentence_names_the_role_the_action_and_how_far_it_goes() {
    let r = "Editor";
    assert_eq!(
        summary(r, "articles", &draft("select"), ""),
        "Editor can see all articles."
    );
    let mut edit = draft("update");
    edit.items = published();
    assert_eq!(
        summary(r, "articles", &edit, ""),
        "Editor can edit articles where status is not “published”."
    );
    // Issue #245: the owner is picked from fields, and the sentence names the field the person picked.
    let mut own = draft("delete");
    own.items = Scope::Own("author.user_id".into());
    assert_eq!(
        summary(r, "articles", &own, "author's user"),
        "Editor can delete only the articles where author's user is the signed-in person."
    );
    // No owner picked yet: the sentence says a field is still to be chosen.
    assert_eq!(
        summary(r, "articles", &own, ""),
        "Editor can delete only their own articles, once a field says who owns them."
    );
}

#[test]
fn the_sentence_adds_the_fields_and_what_may_be_saved() {
    let mut edit = draft("update");
    edit.items = Scope::Own("author.user_id".into());
    edit.fields = Some(vec!["title".into(), "slug".into()]);
    edit.save = published();
    assert_eq!(
        summary("Editor", "articles", &edit, "author's user"),
        "Editor can edit only the articles where author's user is the signed-in person, only the fields title, slug, what they save must match: status is not “published”."
    );
    let mut add = draft("insert");
    add.save = Scope::Own("author".into());
    assert_eq!(
        summary("Editor", "articles", &add, ""),
        "Editor can add articles, what they save must be their own."
    );
    let mut see = draft("select");
    see.save = published();
    see.fields = Some(vec!["name".into()]);
    assert_eq!(
        summary("Editor", "people", &see, ""),
        "Editor can see all people, only the fields name.",
        "a read has no save question"
    );
    // The boxes above say which ones; a long list is counted, so the sentence leaves room for them on a phone (issue #1141).
    let names = |n: usize| (1..=n).map(|i| format!("f{i}")).collect();
    see.fields = Some(names(6));
    assert_eq!(
        summary("Editor", "people", &see, ""),
        "Editor can see all people, only the fields f1, f2, f3, f4, f5, f6."
    );
    see.fields = Some(names(7));
    assert_eq!(
        summary("Editor", "people", &see, ""),
        "Editor can see all people, only the 7 chosen fields."
    );
}

#[test]
fn a_verb_for_each_privilege() {
    let words: Vec<String> = ["select", "insert", "update", "delete"]
        .iter()
        .map(|p| verb(p))
        .collect();
    assert_eq!(words, ["see", "add", "edit", "delete"]);
}

#[test]
fn a_rule_with_no_value_yet_asks_for_one_in_a_sentence_of_its_own_and_a_finished_rule_does_not() {
    let label = |f: &str| f.to_uppercase();
    let mut edit = draft("update");
    edit.items = Scope::Rule(vec![Cond {
        field: "status".into(),
        op: Op::Is,
        value: Val::Text(" ".into()),
    }]);
    assert_eq!(
        unfinished(&edit, &label).as_deref(),
        Some("Pick a status to finish this rule.")
    );
    edit.items = published();
    assert_eq!(unfinished(&edit, &label), None);
    // Issue #245: an owner not chosen yet waits for the person to pick the field, and the sentence says it is not chosen yet.
    edit.items = Scope::Own(String::new());
    assert_eq!(
        unfinished(&edit, &label).as_deref(),
        Some("Choose the field that holds the owner.")
    );
    assert_eq!(
        summary("Editors", "articles", &edit, ""),
        "Editors can edit only their own articles, once a field says who owns them."
    );
    edit.items = Scope::Own("author.user_id".into());
    assert_eq!(unfinished(&edit, &label), None);
    assert_eq!(
        summary("Editors", "articles", &edit, "author's user"),
        "Editors can edit only the articles where author's user is the signed-in person."
    );
    // What is saved is asked about only when the privilege asks about it.
    let mut see = draft("select");
    see.save = edit.items.clone();
    assert_eq!(unfinished(&see, &label), None);
    let mut add = draft("insert");
    add.save = Scope::Rule(vec![Cond {
        field: "title".into(),
        op: Op::Is,
        value: Val::Text(String::new()),
    }]);
    assert_eq!(
        unfinished(&add, &label).as_deref(),
        Some("Pick a title to finish this rule.")
    );
}

// Closest test: `the_note_says_which_items_how_many_fields_and_whether_saving_is_limited`, which names the other limits of a cell; this
// one names what is filled in, in the table, the tooltip and the sentence.
#[test]
fn what_is_filled_in_is_counted_in_the_note_and_named_in_the_sentence() {
    let mut add = draft("insert");
    add.presets = vec![
        Preset::new("Status", Fill::Value(serde_json::json!("draft"))),
        Preset::new("Author", Fill::Person),
    ];
    assert_eq!(short_note(&add), "2 filled in");
    assert_eq!(note(&add), "2 filled in");
    assert_eq!(
        summary("Editors", "articles", &add, ""),
        "Editors can add articles, filling in Status, Author."
    );
    add.presets.truncate(1);
    assert_eq!(short_note(&add), "1 filled in");
    // A cell that has a limit as well says both, in the table and in the tooltip.
    add.fields = Some(vec!["Status".into()]);
    assert_eq!(short_note(&add), "some fields · 1 filled in");
    assert_eq!(note(&add), "1 field · 1 filled in");
    add.fields = None;
    // A read has no such block, whatever the draft still holds.
    let mut read = draft("select");
    read.presets = add.presets.clone();
    assert_eq!(note(&read), "custom rule");
}

// Closest test: `a_rule_with_no_value_yet_asks_for_one_in_a_sentence_of_its_own_and_a_finished_rule_does_not`, which sets up the same draft for
// the rules; it cannot be extended because it holds no preset, and the hint of a preset row is a different sentence (issue #1552).
#[test]
fn a_json_row_with_invalid_text_says_so_with_the_label_of_its_field() {
    let label = |f: &str| f.to_uppercase();
    let mut edit = draft("update");
    edit.presets = vec![Preset::new("meta", Fill::Text("{".into()))];
    let hint = unfinished(&edit, &label).unwrap_or_default();
    assert!(hint.starts_with("META isn't valid JSON: "), "{hint}");
    edit.presets = vec![Preset::new("meta", Fill::Text("{}".into()))];
    assert_eq!(unfinished(&edit, &label), None);
}

// Closest test: `a_json_row_with_invalid_text_says_so_with_the_label_of_its_field`; it cannot be extended because it reads the hint, in English,
// and this reads the sentence at the bottom in a language where a name is set apart (issue #1324).
#[test]
fn the_fields_of_the_sentence_are_set_apart_in_arabic() {
    let mut edit = draft("update");
    edit.fields = Some(vec!["Title".into(), "Status".into()]);
    edit.presets = vec![Preset::new("Author", Fill::Text("x".into()))];
    edit.items = Scope::Own("author".into());
    crate::i18n::set_language("ar");
    let said = summary("Editors", "articles", &edit, "Written By");
    crate::i18n::set_language("en");
    for part in [
        "\u{2068}Title\u{2069}, \u{2068}Status\u{2069}",
        "\u{2068}Author\u{2069}",
        "\u{2068}written by\u{2069}",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
}
