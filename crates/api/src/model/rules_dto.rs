//! The formula and the form rules of a field in the requests and answers of the data model (issue #95).

use serde_json::Value;

/// A form rule as the answer shows it.
pub(super) fn rule_wire(
    r: &headla_core::items::rules::Rule,
) -> headla_wire::model_rules::RuleShape {
    headla_wire::model_rules::RuleShape {
        action: r.action.clone(),
        when: r.when.clone(),
        value: r.value.clone(),
        message: r.message.clone(),
    }
}

/// A formula as the services read it: text, or null for none.
pub(super) fn text_or_null(formula: Option<Option<String>>) -> Value {
    formula.flatten().map_or(Value::Null, Value::String)
}

/// The rules of a request as the services read them: a list, or null for none.
pub(super) fn rules_json(rules: Option<Vec<headla_wire::model_rules::RuleShape>>) -> Value {
    rules.map_or(Value::Null, |r| {
        serde_json::to_value(r).unwrap_or(Value::Null)
    })
}

#[cfg(test)]
mod tests {
    use super::super::dto::{field_from_json, field_patch};
    use super::rule_wire;
    use serde_json::{json, Value};

    // Closest test: `body_change_tests::the_bodies_the_admin_writes_the_older_forms_and_a_wrong_type_are_read_as_the_shapes`, about the members with one
    // value; a formula and the list of rules go through steps of their own, in the request and in the answer (issue #95).
    #[test]
    fn a_formula_and_rules_are_read_from_a_new_field_and_a_change_and_answered_whole() {
        let rule =
            json!({"action": "valid", "when": "price > 0", "message": "Too low", "value": "1"});
        let meta = json!({"formula": "price * 2", "rules": [rule]});
        let made =
            field_from_json(&json!({"field": "total", "type": "integer", "meta": meta})).unwrap();
        assert_eq!(made.formula.as_deref(), Some("price * 2"));
        let answered: Vec<_> = made.rules.iter().map(rule_wire).collect();
        assert_eq!(serde_json::to_value(answered).unwrap(), json!([rule]));
        let change = field_patch(&json!({"meta": meta})).unwrap();
        assert_eq!(change.formula, Some(json!("price * 2")));
        assert_eq!(change.rules, Some(json!([rule])));
        // `null` clears the formula and an empty list the rules; a member left out changes nothing.
        let cleared = field_patch(&json!({"meta": {"formula": null, "rules": []}})).unwrap();
        assert_eq!(
            (cleared.formula, cleared.rules),
            (Some(Value::Null), Some(json!([])))
        );
        let other = field_patch(&json!({"meta": {"required": true}})).unwrap();
        assert_eq!((other.formula, other.rules), (None, None));
    }
}
