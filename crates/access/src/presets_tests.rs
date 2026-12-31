//! Presets of grants (issue #1172), pure. The closest tests are those of the column check in `columns.rs`: they refuse and never fill
//! anything in, and that file is near 300 lines, so these are in a file of their own.

use super::*;
use crate::decide::tests::grant;
use serde_json::json;

const NOW: i64 = 1_800_000_000;

fn map(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn articles() -> Collection {
    let mut link = Field::new("author", FieldType::M2o);
    link.related_collection = Some("authors".into());
    // Saved before issue #1229: it gives the link no value, so a preset still fills it.
    link.formula = Some("1 + 1".into());
    let mut created = Field::new("date_created", FieldType::DateTime);
    created.kind = Some("date-created".into());
    let mut total = Field::new("total", FieldType::Integer);
    total.formula = Some("1 + 1".into());
    let plain = [
        ("title", FieldType::String),
        ("status", FieldType::String),
        ("owner", FieldType::String),
        ("seen_at", FieldType::DateTime),
        ("extra", FieldType::Json),
        ("tags", FieldType::M2m),
    ];
    let mut fields = vec![Field::primary_key(), link, created, total];
    fields.extend(plain.map(|(name, kind)| Field::new(name, kind)));
    Collection {
        collection: "articles".into(),
        fields,
        ..Default::default()
    }
}

/// An allow grant `id` of `role` that lists only the title and holds `presets`.
fn holding(id: i64, role: &str, privilege: &str, presets: Value) -> Grant {
    Grant {
        id,
        columns: Some(vec!["title".into()]),
        presets: Some(map(presets)),
        ..grant(role, "articles", privilege, "allow")
    }
}

/// The permission engine over the articles with `grants`, and the right of the public to read them, so a refused field is one the writer knows.
fn engine(mut grants: Vec<Grant>) -> Access {
    grants.push(grant(ANON_ROLE, "articles", "select", "allow"));
    let snap = Snapshot {
        collections: vec![articles()],
        grants,
        ..Default::default()
    };
    let runtime = tokio::runtime::Builder::new_current_thread().build();
    let built = runtime.unwrap().block_on(Access::build(snap));
    built.unwrap()
}

/// The person "w" with the role `writer`.
fn writer() -> Caller {
    Caller {
        user: Some("w".into()),
        roles: vec!["writer".into()],
        ..Caller::anon()
    }
}

/// The values of the write `sent` by `who` for `privilege`, under `grants`.
fn written(grants: Vec<Grant>, who: &Caller, privilege: &str, sent: Value) -> ApiResult<Value> {
    let done = checked_write(
        &engine(grants),
        &articles(),
        who,
        privilege,
        &map(sent),
        NOW,
    );
    done.map(|f| Value::Object(f.values))
}

/// The values of a new item whose title is "x", under `grants`.
fn made(grants: Vec<Grant>, who: &Caller) -> Option<Value> {
    written(grants, who, "insert", json!({"title": "x"})).ok()
}

fn draft() -> Grant {
    holding(1, "writer", "insert", json!({"status": "draft"}))
}

#[test]
fn a_preset_fills_a_field_the_request_leaves_out() {
    let mut open = draft();
    open.columns = None;
    let filled = made(vec![open], &writer());
    assert_eq!(filled, Some(json!({"title": "x", "status": "draft"})));
}

#[test]
fn a_preset_does_not_replace_a_field_the_request_sends() {
    let mut open = draft();
    open.columns = None;
    for given in [json!("live"), json!(null)] {
        let sent = json!({"status": given});
        let kept = written(vec![open.clone()], &writer(), "insert", sent.clone());
        assert_eq!(kept.ok(), Some(sent));
    }
}

#[test]
fn a_preset_fills_a_field_the_caller_may_not_write() {
    let filled = made(vec![draft()], &writer());
    assert_eq!(filled, Some(json!({"title": "x", "status": "draft"})));
}

#[test]
fn sending_a_field_the_caller_may_not_write_is_still_refused() {
    // Also with the very value the preset gives.
    let sent = json!({"title": "x", "status": "draft"});
    let refused = written(vec![draft()], &writer(), "insert", sent);
    assert!(matches!(refused, Err(ApiError::ForbiddenBecause(m)) if m.contains("status")));
}

#[test]
fn presets_of_a_grant_the_caller_does_not_hold_are_not_applied() {
    let held = holding(1, "writer", "insert", json!({}));
    let mut denied = holding(2, "writer", "insert", json!({"status": "of a deny"}));
    denied.effect = "deny".into();
    let mut elsewhere = holding(3, "writer", "insert", json!({"status": "elsewhere"}));
    elsewhere.collection = "authors".into();
    let editors = holding(4, "editor", "insert", json!({"status": "of the editors"}));
    let public = holding(5, ANON_ROLE, "insert", json!({"status": "of the public"}));
    let grants = vec![held, denied, elsewhere, editors, public];
    assert_eq!(made(grants.clone(), &writer()), Some(json!({"title": "x"})));
    // The members of a role hold the grants of the role it is based on, and the public its own.
    let based = Caller {
        held: vec!["editor".into()],
        ..writer()
    };
    let status = |who: &Caller| made(grants.clone(), who).map(|v| v["status"].clone());
    assert_eq!(status(&based), Some(json!("of the editors")));
    assert_eq!(status(&Caller::anon()), Some(json!("of the public")));
}

#[test]
fn the_lowest_grant_id_wins_for_one_field() {
    let second = holding(9, "writer", "insert", json!({"status": "9", "owner": "9"}));
    let first = holding(3, "editor", "insert", json!({"status": "3"}));
    let both = Caller {
        roles: vec!["editor".into(), "writer".into()],
        ..writer()
    };
    let expected = json!({"title": "x", "status": "3", "owner": "9"});
    // Whatever order the grants are read in.
    for grants in [vec![second.clone(), first.clone()], vec![first, second]] {
        assert_eq!(made(grants, &both), Some(expected.clone()));
    }
}

#[test]
fn a_create_preset_is_not_applied_on_update_and_the_reverse() {
    let grants = vec![
        holding(1, "writer", "insert", json!({"status": "made"})),
        holding(2, "writer", "update", json!({"status": "changed"})),
    ];
    for (privilege, status) in [("insert", "made"), ("update", "changed")] {
        let filled = written(grants.clone(), &writer(), privilege, json!({}));
        assert_eq!(filled.ok(), Some(json!({"status": status})));
    }
}

#[test]
fn an_administrator_gets_no_preset() {
    let admin = Caller {
        superuser: true,
        ..writer()
    };
    assert_eq!(made(vec![draft()], &admin), Some(json!({"title": "x"})));
}

#[test]
fn a_preset_that_names_no_plain_column_is_passed_over() {
    let all = json!({"id": 7, "date_created": "2020-01-01", "total": 1, "tags": [1], "gone": 1, "author": {"name": "new"},
        "extra": {"a": 1}, "status": "draft"});
    let filled = made(vec![holding(1, "writer", "insert", all)], &writer());
    let expected = json!({"title": "x", "extra": {"a": 1}, "status": "draft"});
    assert_eq!(filled, Some(expected));
    let linked = made(
        vec![holding(1, "writer", "insert", json!({"author": 4}))],
        &writer(),
    );
    assert_eq!(linked, Some(json!({"title": "x", "author": 4})));
}

// Closest test: the one above, whose articles are linked to one collection only; a junction needs two links (issue #1840).
#[test]
fn a_preset_fills_a_link_order_only_where_it_is_a_persons_own() {
    let mut c = articles();
    c.fields.push(Field::new("editor", FieldType::M2o));
    c.fields.push(Field::new("link_order", FieldType::Uuid));
    let why = |c: &Collection| c.field("link_order").and_then(|f| unfillable(c, f));
    assert_eq!(why(&c), None);
    c.indexes.push(Index {
        name: "pair".into(),
        fields: vec!["author".into(), "editor".into()],
        unique: true,
    });
    assert_eq!(why(&c), Some("is filled in by Headla"));
}

/// A grant whose presets are the two variables, on columns that take them and on ones that do not.
fn with_variables() -> Filled {
    let presets = json!({"owner": {"_fn": "auth.uid"}, "seen_at": {"_fn": "now"}, "extra": {"_fn": "now"},
        "author": {"_fn": "auth.uid"}, "status": "draft"});
    let grants = vec![holding(1, "writer", "insert", presets)];
    let sent = map(json!({"title": "x"}));
    let c = articles();
    checked_write(&engine(grants), &c, &writer(), "insert", &sent, NOW)
        .unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn a_variable_is_the_person_or_the_time_of_the_write_and_is_not_kept_for_later() {
    let filled = with_variables();
    let time = json!(iso_of(NOW));
    let expected = json!({"title": "x", "owner": "w", "author": "w", "seen_at": time, "extra": time, "status": "draft"});
    assert_eq!(Value::Object(filled.values.clone()), expected);
    let kept = Value::Object(filled.kept());
    assert_eq!(kept, json!({"title": "x", "status": "draft"}));
    assert_eq!(filled.kept_presets(), ["status"]);
}

// Closest test: the one above, whose variables all have a value; this is what is left alone.
#[test]
fn a_moved_now_is_not_taken_for_the_time_of_the_write() {
    // Only `{"_fn": "now"}` stands for the time of the write. A moved one is a plain value, which a date field then refuses.
    let moved = json!({"_fn": "now", "offset": "-7d"});
    let grant = holding(1, "writer", "insert", json!({"seen_at": moved}));
    let expected = json!({"title": "x", "seen_at": moved});
    assert_eq!(made(vec![grant], &writer()), Some(expected));
}

#[test]
fn the_database_gives_a_variable_to_a_column_that_takes_it() {
    let filled = with_variables();
    let c = articles();
    let row_of = |values: &Map<String, Value>| -> Row {
        let columns = values.iter().filter_map(|(k, v)| Some((c.field(k)?, v)));
        columns
            .map(|(f, v)| (f.clone(), ColumnValue::Value(v.clone().into())))
            .collect()
    };
    let at = |row: Row, name: &str| row.into_iter().find(|(f, _)| f.field == name).map(|x| x.1);
    let row = || filled.columns(row_of(&filled.values));
    assert_eq!(at(row(), "owner"), Some(ColumnValue::CurrentUser));
    assert_eq!(at(row(), "seen_at"), Some(ColumnValue::Now));
    let value = |v: Value| Some(ColumnValue::Value(v.into()));
    assert_eq!(at(row(), "extra"), value(json!(iso_of(NOW))));
    assert_eq!(at(row(), "author"), value(json!("w")));
    assert_eq!(at(row(), "status"), value(json!("draft")));
    // A form rule that gave the field another value wins.
    let mut ruled = filled.values.clone();
    ruled.insert("owner".into(), json!("someone else"));
    let row = filled.columns(row_of(&ruled));
    assert_eq!(at(row, "owner"), value(json!("someone else")));
}

#[test]
fn a_saved_change_is_sent_again_without_what_presets_gave() {
    let saved = map(json!({"title": "x", "status": "draft"}));
    let again = |grants: Vec<Grant>, presets: &[String]| {
        let sent = Value::Object(sent_again(&saved, presets));
        written(grants, &writer(), "insert", sent)
    };
    let by_preset = ["status".to_string()];
    // The preset of today counts, whatever it was when the change was saved, and none when it is gone.
    let today = holding(1, "writer", "insert", json!({"status": "review"}));
    let changed = again(vec![today], &by_preset);
    assert_eq!(
        changed.ok(),
        Some(json!({"title": "x", "status": "review"}))
    );
    let gone = again(vec![holding(1, "writer", "insert", json!({}))], &by_preset);
    assert_eq!(gone.ok(), Some(json!({"title": "x"})));
    // A status that someone sent stays, and the check refuses it, also when it is the value of the caller's own preset.
    let refused = again(vec![draft()], &[]);
    assert!(matches!(refused, Err(ApiError::ForbiddenBecause(m)) if m.contains("status")));
}
