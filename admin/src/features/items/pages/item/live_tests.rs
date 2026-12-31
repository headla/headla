//! Tests of the live form: formulas, rules and locks as the item form works them out (issue #95).

use super::*;
use crate::presentation::shared::draft::form;
use headla_core::items::rules::Rule;

fn field(name: &str, kind: &str) -> FieldInfo {
    FieldInfo {
        field: name.into(),
        kind: kind.into(),
        control: "text".into(),
        ..FieldInfo::default()
    }
}

fn info(fields: Vec<FieldInfo>) -> CollectionInfo {
    CollectionInfo {
        name: "sums".into(),
        fields,
        ..CollectionInfo::default()
    }
}

// No admin test covers the form's formulas and rules; the closest is `lock::tests`, which words a locked field and cannot be extended
// because it never works a value out.
#[test]
fn typing_one_and_four_shows_five_in_the_calculated_field() {
    let mut c = field("c", "integer");
    c.formula = Some("a + b".into());
    let model = info(vec![field("a", "integer"), field("b", "integer"), c]);
    let live = of(&model, &form(&[("a", "1"), ("b", "4"), ("c", "")]), None, 0);
    assert_eq!(live.calculated.get("c").map(String::as_str), Some("5"));
    let half = of(&model, &form(&[("a", "1"), ("b", "")]), None, 0);
    assert_eq!(
        half.calculated.get("c").map(String::as_str),
        Some(""),
        "an empty field gives an empty result"
    );
    // A very small result is written out, as the server keeps it, so the form can read its own text again (issue #1880).
    let mut twice = field("twice", "float");
    twice.formula = Some("price * 2".into());
    let model = info(vec![field("price", "float"), twice.clone()]);
    let live = of(&model, &form(&[("price", "0.000001")]), None, 0);
    assert_eq!(live.calculated["twice"], "0.000002");
    let sent = value_of(&twice, live.calculated["twice"].clone());
    assert_eq!(sent, Ok(serde_json::json!("0.000002")));
}

fn stored(status: &str) -> Map<String, Value> {
    serde_json::json!({"status": status})
        .as_object()
        .cloned()
        .unwrap_or_default()
}

// The closest test is `rules_hide_require_lock_and_set` below; it is at the length limit, and this one needs a stored item.
#[test]
fn a_lock_is_judged_on_the_stored_item_as_the_server_does() {
    let mut price = field("price", "float");
    price.rules = vec![Rule {
        action: "readonly".into(),
        when: "status == 'published'".into(),
        value: None,
        message: None,
    }];
    let model = info(vec![field("status", "string"), price]);
    let (published, draft) = (stored("published"), stored("draft"));
    let typed = |status: &str, at| of(&model, &form(&[("status", status)]), at, 0);
    assert!(typed("draft", Some(&published)).readonly.contains("price"));
    assert!(typed("published", Some(&draft)).readonly.is_empty());
    assert!(typed("published", None).readonly.is_empty());
}

#[test]
fn rules_hide_require_lock_and_set() {
    let rule = |action: &str, when: &str, value: Option<&str>| Rule {
        action: action.into(),
        when: when.into(),
        value: value.map(Into::into),
        message: None,
    };
    let mut code = field("discount_code", "string");
    code.rules = vec![rule("show", "has_discount", None)];
    let mut end = field("end_date", "string");
    end.rules = vec![rule("required", "kind == 'event'", None)];
    let mut price = field("price", "float");
    price.rules = vec![rule("readonly", "status == 'published'", None)];
    let mut shipping = field("shipping", "float");
    shipping.rules = vec![rule("set", "total > 100", Some("0"))];
    let model = info(vec![
        field("has_discount", "boolean"),
        code,
        field("kind", "string"),
        end,
        field("status", "string"),
        price,
        field("total", "float"),
        shipping,
    ]);
    let (published, draft) = (stored("published"), stored("draft"));
    let live = of(
        &model,
        &form(&[
            ("has_discount", "false"),
            ("kind", "event"),
            ("status", "published"),
            ("total", "150"),
        ]),
        Some(&published),
        0,
    );
    assert!(live.hidden.contains("discount_code"));
    assert!(live.required.contains("end_date"));
    assert!(live.readonly.contains("price"));
    assert_eq!(live.set.get("shipping").map(String::as_str), Some("0"));
    let calm = of(
        &model,
        &form(&[
            ("has_discount", "true"),
            ("kind", "post"),
            ("status", "draft"),
            ("total", "5"),
        ]),
        Some(&draft),
        0,
    );
    assert!(
        calm.hidden.is_empty()
            && calm.required.is_empty()
            && calm.readonly.is_empty()
            && calm.set.is_empty()
    );
    let drawn = adjust(model.fields[5].clone(), &live, &model);
    assert!(drawn.readonly && !drawn.help_text.is_empty());
    assert!(adjust(model.fields[3].clone(), &live, &model).required);
}

// The closest test is `rules_hide_require_lock_and_set` above; it is at the length limit and has no link.
#[test]
fn a_link_to_a_person_keeps_what_was_picked_whatever_a_stored_set_rule_says() {
    let mut owner = field("owner", "uuid");
    owner.rules = vec![Rule {
        action: "set".into(),
        when: "true".into(),
        value: Some("'x'".into()),
        message: None,
    }];
    let set = |f: &FieldInfo| of(&info(vec![f.clone()]), &form(&[("owner", "")]), None, 0).set;
    assert!(set(&owner).contains_key("owner"), "a plain uuid");
    owner.related = Some("users".into());
    assert!(set(&owner).is_empty());
}

#[test]
fn a_formula_is_shown_with_the_labels_of_its_fields() {
    let mut a = field("price", "float");
    a.label = "Unit price".into();
    let model = info(vec![a, field("qty", "float")]);
    assert_eq!(
        readable("price * qty + 'qty'", &model),
        "Unit price * Qty + 'qty'"
    );
    // An escaped quote does not end the text: what follows it is still text, not a field name.
    assert_eq!(readable("'it\\'s qty' + qty", &model), "'it\\'s qty' + Qty");
}

#[test]
fn a_collection_without_formulas_or_rules_costs_nothing() {
    let model = info(vec![field("a", "integer")]);
    assert_eq!(of(&model, &form(&[("a", "1")]), None, 0), Live::default());
}

// The closest test is `rules_hide_require_lock_and_set` above; it is at the length limit and its fields have no project lock.
#[test]
fn a_field_the_project_made_read_only_keeps_its_reason_when_a_rule_locks_it_too() {
    let model = CollectionInfo {
        name: "sums".into(),
        ..CollectionInfo::default()
    };
    let live = Live {
        readonly: ["price".to_string()].into(),
        ..Live::default()
    };
    let mut price = field("price", "integer");
    price.readonly = true;
    let drawn = adjust(price, &live, &model);
    assert!(drawn.readonly && !drawn.locked_by_rule);
    assert_eq!(
        crate::features::items::pages::item::lock::read_only_reason(&drawn),
        "Read-only: set in the project"
    );
}
