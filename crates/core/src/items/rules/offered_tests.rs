//! The actions a field can have (`actions::offered`, issue #1425), which the Rules tab of the admin lists, and that the data model
//! check agrees with them.

use super::rules_tests::{coll, num, ruled};
use super::{actions, check_collection};
use crate::model::types::{m2m, m2o, o2m, o2o, o2o_inverse, uuid};
use crate::model::Field;

fn ids(f: &Field) -> Vec<&'static str> {
    actions::offered(f).iter().map(|a| a.id()).collect()
}

// Closest test: `a_required_rule_is_refused_on_a_field_without_a_column_and_the_rules_that_need_none_are_not` (check_tests); it says
// what the check refuses, this one says what is offered and that the two agree for every action.
#[test]
fn a_field_is_offered_the_actions_the_check_lets_it_have() {
    let mut link = Field::new("author", m2o::TYPE);
    link.related_collection = Some("people".into());
    assert_eq!(ids(&link), ["show", "required", "readonly", "valid"]);
    for kind in [o2m::TYPE, m2m::TYPE, o2o_inverse::TYPE] {
        assert_eq!(
            ids(&Field::new("lines", kind)),
            ["show", "readonly", "valid"]
        );
    }
    assert_eq!(
        ids(&num("price")),
        ["show", "required", "readonly", "set", "valid"]
    );
    assert_eq!(
        ids(&Field::new("code", uuid::TYPE)),
        ["show", "required", "readonly", "set", "valid"]
    );
    assert_eq!(
        ids(&Field::primary_key()),
        ["show", "required", "readonly", "valid"]
    );
    let mut person = Field::new("owner", uuid::TYPE);
    person.related_collection = Some("users".into());
    // Every kind where the check and the list could differ: the key, each link, a plain uuid and the link to a person.
    let kinds = [m2m::TYPE, o2o_inverse::TYPE, o2o::TYPE, uuid::TYPE];
    let mut fields = vec![link, Field::new("lines", o2m::TYPE), num("price"), person];
    fields.extend(kinds.map(|k| Field::new("other", k)));
    fields.push(Field::primary_key());
    for f in fields {
        for action in actions::shared().ids() {
            // A value that fits the field: a number for a number, a text for the uuid.
            let sample = if f.field_type == uuid::TYPE {
                "'x'"
            } else {
                "1"
            };
            let value = (action == "set").then_some(sample);
            let c = coll(vec![ruled(f.clone(), action, "true", value, None)]);
            let accepted = check_collection(&c).is_ok();
            assert_eq!(
                accepted,
                ids(&f).contains(&action),
                "{} {:?} {action}",
                f.field,
                f.field_type
            );
        }
    }
}
