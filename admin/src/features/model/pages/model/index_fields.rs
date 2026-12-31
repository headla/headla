//! The boxes of the form of a new index, as pure code (issue #281): it starts with one, "Add field" adds the next (up to eight), a field can be
//! chosen in one box only, and what is chosen keeps its order. Create waits for two fields.

use crate::i18n::t;

/// The most fields an index takes.
pub const MOST_FIELDS: usize = 8;

/// The fields that box `at` offers: all of them but those chosen in the other boxes (its own choice stays, so it can be seen).
pub fn options_for(
    choices: &[(String, String)],
    boxes: &[String],
    at: usize,
) -> Vec<(String, String)> {
    choices
        .iter()
        .filter(|(field, _)| boxes.iter().enumerate().all(|(i, b)| i == at || b != field))
        .cloned()
        .collect()
}

/// May another box be added: the last one has a field, there are fewer than eight, and a field is left to choose.
pub fn can_add(choices: &[(String, String)], boxes: &[String]) -> bool {
    boxes.len() < MOST_FIELDS
        && boxes.last().is_some_and(|b| !b.is_empty())
        && choices.iter().any(|(f, _)| !boxes.contains(f))
}

/// The fields chosen, in order, without the empty boxes.
pub fn chosen(boxes: &[String]) -> Vec<String> {
    boxes.iter().filter(|b| !b.is_empty()).cloned().collect()
}

/// What is wrong with the choice: fewer than two fields, or one twice (the boxes do not offer it, but a stale choice could hold it).
pub fn problem(boxes: &[String]) -> Option<String> {
    let fields = chosen(boxes);
    let twice = fields
        .iter()
        .enumerate()
        .any(|(i, f)| fields[..i].contains(f));
    if twice {
        Some(t!("model-model-index-field-twice"))
    } else if fields.len() < 2 {
        Some(t!("model-model-index-needs-two"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices() -> Vec<(String, String)> {
        ["status", "views", "author"]
            .iter()
            .map(|f| (f.to_string(), f.to_string()))
            .collect()
    }

    fn boxes(list: &[&str]) -> Vec<String> {
        list.iter().map(|b| b.to_string()).collect()
    }

    fn names(list: Vec<(String, String)>) -> Vec<String> {
        list.into_iter().map(|c| c.0).collect()
    }

    #[test]
    fn a_box_does_not_offer_what_another_has_but_keeps_its_own() {
        let held = boxes(&["status", "views", ""]);
        assert_eq!(
            names(options_for(&choices(), &held, 0)),
            ["status", "author"]
        );
        assert_eq!(
            names(options_for(&choices(), &held, 1)),
            ["views", "author"]
        );
        assert_eq!(names(options_for(&choices(), &held, 2)), ["author"]);
    }

    #[test]
    fn another_box_needs_a_field_in_the_last_one_a_field_left_and_fewer_than_eight() {
        assert!(!can_add(&choices(), &boxes(&[""])), "the last box is empty");
        assert!(can_add(&choices(), &boxes(&["status"])));
        assert!(
            !can_add(&choices(), &boxes(&["status", "views", "author"])),
            "no field is left"
        );
        let many: Vec<(String, String)> = (0..10)
            .map(|i| (format!("f{i}"), format!("f{i}")))
            .collect();
        let eight: Vec<String> = (0..8).map(|i| format!("f{i}")).collect();
        assert!(!can_add(&many, &eight), "eight is the most");
        assert!(can_add(&many, &eight[..7]));
    }

    #[test]
    fn the_choice_keeps_its_order_and_needs_two_different_fields() {
        assert_eq!(
            chosen(&boxes(&["views", "", "status"])),
            ["views", "status"]
        );
        assert!(problem(&boxes(&["status"])).is_some_and(|m| m.contains("at least two")));
        assert!(problem(&boxes(&["status", ""])).is_some());
        assert_eq!(problem(&boxes(&["status", "views"])), None);
        assert!(problem(&boxes(&["status", "status"])).is_some_and(|m| m.contains("once")));
    }
}
