//! The colours of the editor, the marks on the ones that fail, and the colour typed in a box.

use super::*;
use headla_core::users::theme::Base;

#[test]
fn a_theme_that_passes_has_eight_rows_and_no_marks() {
    let rows = rows(&CustomTheme::from_base(Base::Dark));
    assert_eq!(rows.len(), 8);
    assert!(rows.iter().all(|r| r.problems.is_empty()));
    assert_eq!(rows[0].name, "accent");
    assert_eq!(rows[0].value, "#7aaeff");
}

#[test]
fn the_colours_of_a_failing_pair_are_marked_with_the_ratio_and_the_minimum() {
    let mut theme = CustomTheme::from_base(Base::Light);
    theme.colours.insert("text".into(), "#cccccc".into());
    let marked: Vec<(&str, usize)> = rows(&theme)
        .iter()
        .map(|r| (r.name, r.problems.len()))
        .collect();
    for (name, count) in marked {
        match name {
            "text" | "surface" | "background" => {
                assert!(count > 0, "{name} is part of a failing pair")
            }
            "success" | "warning" | "danger" => assert_eq!(count, 0, "{name}"),
            _ => {}
        }
    }
    let text = rows(&theme).into_iter().find(|r| r.name == "text");
    let first = text
        .and_then(|r| r.problems.first().cloned())
        .unwrap_or_default();
    assert!(
        first.contains(":1 and needs ") && first.ends_with(":1."),
        "{first}"
    );
}

#[test]
fn at_most_two_marks_are_shown_for_a_colour() {
    let mut theme = CustomTheme::from_base(Base::Light);
    theme.colours.insert("surface".into(), "#d0d0d0".into());
    theme.colours.insert("text".into(), "#c0c0c0".into());
    assert!(rows(&theme).iter().all(|r| r.problems.len() <= 2));
}
