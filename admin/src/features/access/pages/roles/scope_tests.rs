//! Which items a question is about: all, their own, rows of the builder, or a filter of its own.

use super::rule::{Op, Val};
use super::*;
use crate::features::access::pages::roles::owner::guess_owner;
use serde_json::json;

fn row(field: &str, op: Op, value: &str) -> Cond {
    Cond {
        field: field.into(),
        op,
        value: Val::Text(value.into()),
    }
}

#[test]
fn a_filter_is_all_own_rows_or_a_filter_of_its_own() {
    assert_eq!(scope_of(&None), Scope::All);
    assert_eq!(scope_of(&Some(Value::Null)), Scope::All);
    assert_eq!(
        scope_of(&Some(own_rule("author"))),
        Scope::Own("author".into())
    );
    assert_eq!(
        scope_of(&Some(json!({"status": {"_eq": "published"}}))),
        Scope::Rule(vec![row("status", Op::Is, "published")])
    );
    // Two fields, one of them "mine": rows of the builder, not an "own".
    assert!(matches!(
        scope_of(&Some(json!({"a": {"_eq": {"_fn": "auth.uid"}}, "b": {"_eq": 1}}))),
        Scope::Rule(rows) if rows.len() == 2
    ));
    // A path into a related item that holds the person's id is "their own", too.
    assert_eq!(
        scope_of(&Some(
            json!({"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}})
        )),
        Scope::Own("author.user_id".into())
    );
    assert_eq!(
        filter_of(&Scope::Own("author.user_id".into()), "USING"),
        Ok(json!({"author": {"user_id": {"_eq": {"_fn": "auth.uid"}}}}))
    );
    // What the builder cannot show stays as text.
    assert!(matches!(
        scope_of(&Some(json!({"_or": [{"a": {"_eq": 1}}, {"b": {"_eq": 2}}]}))),
        Scope::Custom(text) if text.contains("_or")
    ));
}

#[test]
fn a_scope_makes_its_filter_or_says_what_is_wrong() {
    assert_eq!(filter_of(&Scope::All, "USING"), Ok(Value::Null));
    assert_eq!(
        filter_of(&Scope::Own("author".into()), "USING"),
        Ok(own_rule("author"))
    );
    assert!(filter_of(&Scope::Own(" ".into()), "USING").is_err());
    assert!(filter_of(&Scope::Rule(vec![]), "USING").is_err());
    assert!(filter_of(&Scope::Rule(vec![row("status", Op::Is, "")]), "USING").is_err());
    assert_eq!(
        filter_of(
            &Scope::Rule(vec![row("status", Op::Is, "published")]),
            "USING"
        ),
        Ok(json!({"status": {"_eq": "published"}}))
    );
    assert!(filter_of(&Scope::Custom("".into()), "USING").is_err());
    // Issue #245: the owner is picked from fields, so a text that is not a saved filter object is refused, not read as a sentence.
    assert!(filter_of(
        &Scope::Custom("the author's user is the signed-in person".into()),
        "USING"
    )
    .is_err());
    // Issue #432: the message names the rule (USING or CHECK) and says what is wrong with its JSON.
    let broken = filter_of(&Scope::Custom("{nope".into()), "CHECK").unwrap_err();
    assert!(
        broken.contains("CHECK") && broken.contains("line 1"),
        "{broken}"
    );
    let list = filter_of(&Scope::Custom("[1]".into()), "USING").unwrap_err();
    assert!(
        list.contains("USING") && list.contains("curly brace"),
        "{list}"
    );
    assert_eq!(
        filter_of(
            &Scope::Custom(r#"{"a": {"b": {"_eq": "x"}}}"#.into()),
            "USING"
        ),
        Ok(json!({"a": {"b": {"_eq": "x"}}}))
    );
}

#[test]
fn the_questions_of_the_panel_depend_on_the_privilege() {
    let asked = |p: &str| (asks_items(p), asks_fields(p), asks_save(p));
    assert_eq!(asked("select"), (true, true, false));
    assert_eq!(asked("insert"), (false, true, true));
    assert_eq!(asked("update"), (true, true, true));
    assert_eq!(asked("delete"), (true, false, false));
}

#[test]
fn another_answer_keeps_what_was_made_for_it_and_offers_a_start_otherwise() {
    let fields = ["id".to_string(), "author".to_string(), "status".to_string()];
    assert_eq!(guess_owner(&fields), "author");
    // Issue #245: the guess is made among the fields that can hold a person and only by name; a field by position is never guessed.
    assert_eq!(guess_owner(&["id".to_string()]), "");
    assert_eq!(guess_owner(&[]), "");
    let ctx = |owner| (owner, fields.as_slice());
    let own = Scope::Own("author".into());
    assert_eq!(with_kind(&own, "own", ctx("x")), own);
    assert_eq!(with_kind(&Scope::All, "own", ctx("author")), own);
    assert_eq!(with_kind(&own, "all", ctx("x")), Scope::All);
    let start = with_kind(&Scope::All, "rule", ctx("x"));
    assert_eq!(scope_kind(&start), "rule");
    assert!(
        matches!(&start, Scope::Rule(rows) if rows.len() == 1 && rows[0].field == "status"),
        "one empty row to fill in"
    );
    let typed = Scope::Rule(vec![row("a", Op::Is, "1")]);
    assert_eq!(with_kind(&typed, "rule", ctx("x")), typed);
    let own_text = Scope::Custom("{\"a\": 1}".into());
    assert_eq!(with_kind(&own_text, "rule", ctx("x")), own_text);
    assert_eq!(scope_kind(&own_text), "rule");
    // Issue #245: with no owner field to offer, "own" waits for the person to pick one (the picker starts empty).
    assert_eq!(
        with_kind(&Scope::All, "own", ("", fields.as_slice())),
        Scope::Own(String::new())
    );
    // Issue #245: the owner that is not chosen yet becomes rows when "rule" is chosen, and a rule written as text is kept.
    let asked = with_kind(&Scope::All, "own", ("", fields.as_slice()));
    assert!(matches!(with_kind(&asked, "rule", ctx("x")), Scope::Rule(rows) if rows.len() == 1));
    assert_eq!(
        with_kind(&asked, "own", ("author", fields.as_slice())),
        Scope::Own("author".into())
    );
    assert_eq!(scope_kind(&asked), "own");
}
