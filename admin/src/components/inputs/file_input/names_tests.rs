//! Tests of the names a FileInput shows.

use super::shown;

#[test]
fn a_plain_name_leaves_the_file_type_off_and_a_normal_one_keeps_it() {
    let names = vec![
        "headla-model.json".to_string(),
        ".hidden".to_string(),
        "plain".to_string(),
    ];
    assert_eq!(shown(&names, true), "headla-model, .hidden, plain");
    assert_eq!(shown(&names, false), "headla-model.json, .hidden, plain");
}
