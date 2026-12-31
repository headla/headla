//! Formulas that a model saved before issue #1832 may hold: one with an error in a branch that no sample takes holds up no change of
//! a field it does not read. In a file of their own, because `check_tests.rs` is at its size limit.

use super::check_change;
use super::rules_tests::{calc, coll, num, refused_field, ruled};
use crate::model::types::json;
use crate::model::{Collection, Field};

// Closest test: `a_required_rule_stored_on_links_stops_only_a_change_of_its_own_field` in `check_tests.rs`; that file is at its size limit.
#[test]
fn an_error_in_an_untaken_branch_stops_only_a_change_of_its_field_or_of_one_it_reads() {
    let wrong = "if(a > 0, 1, upper(a))";
    let set = |when, value| ruled(num("s"), "set", when, Some(value), None);
    let holders = [
        calc("s", wrong),
        set("true", wrong),
        set("if(a > 0, true, upper(a) == 'x')", "1"),
    ];
    for holder in holders {
        let c = coll(vec![num("a"), num("b"), holder]);
        let refused = |changed: &[&str]| refused_field(&c, changed);
        assert_eq!((refused(&[]), refused(&["b"])), (None, None));
        assert_eq!(refused(&["s"]).as_deref(), Some("s"));
        assert_eq!(refused(&["b", "a"]).as_deref(), Some("s"));
    }
}

// Closest test: the one above. Its formulas are refused once their own field changes; this one could always be saved and still can.
#[test]
fn a_map_built_from_a_json_field_stops_no_change() {
    let j = Field::new("j", json::TYPE);
    let c = coll(vec![num("b"), j, calc("s", "upper({'x': j})")]);
    for changed in ["b", "j", "s"] {
        assert_eq!(refused_field(&c, &[changed]), None, "{changed}");
    }
}

// Closest test: the first one of this file. It has four fields; here a formula or rule read again for each changed field would take minutes.
#[test]
fn a_change_of_many_fields_reads_each_rule_only_a_few_times() {
    let (done, answers) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let names = |start: &str| (0..200).map(|i| format!("{start}{i}")).collect::<Vec<_>>();
        let (plain, holders) = (names("n"), names("s"));
        let with_rules = |name: &String| {
            (0..20).fold(num(name), |f, _| {
                ruled(f, "set", "x > 0 && x < 9", Some("x + 1"), None)
            })
        };
        let fields = plain.iter().map(|name| num(name));
        let fields = fields.chain(holders.iter().map(with_rules));
        let c: Collection = coll(fields.chain([num("x")]).collect());
        let all: Vec<&str> = c.fields.iter().map(|f| f.field.as_str()).collect();
        let plain: Vec<&str> = plain.iter().map(String::as_str).collect();
        // Every field is changed, as in a model import; then only fields that no rule reads.
        let _ = done.send([&all, &plain].map(|changed| check_change(&c, changed).is_ok()));
    });
    // It takes about 2 seconds; with a parse of every rule for each changed field it took 56.
    let limit = std::time::Duration::from_secs(20);
    assert_eq!(answers.recv_timeout(limit), Ok([true, true]));
}
