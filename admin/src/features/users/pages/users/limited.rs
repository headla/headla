//! How the form of a person shows the boxes that the signed-in person may not write: one note for each tab that has such boxes (issue #1249),
//! no example in them, which would read as the value that is stored, and no such box at all for a new person, of whom nothing is stored (issue #1480).

use crate::i18n::t;
use dioxus::prelude::*;

/// The note that a list on the grant locks the boxes it leaves out; `adds`: that the form of a new person has no such box.
#[component]
pub fn LimitedNote(#[props(default)] adds: bool) -> Element {
    rsx! {
        div { class: "description", "data-testid": "user-fields-limited",
            if adds { {t!("users-users-new-fields-limited")} } else { {t!("users-user-fields-limited")} }
        }
    }
}

/// Is a part of the form drawn: of a person who exists always, as its boxes show what is stored; of a new one only while it is `open` to fill in.
pub fn drawn(editing: bool, open: bool) -> bool {
    editing || open
}

/// The example of an empty box: `text` while it is `open` to type in, nothing in a locked one.
pub fn example(open: bool, text: String) -> String {
    if open {
        text
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    // New: the closest test, `a_password_is_offered_only_for_a_person_known_to_have_accepted` (`form.rs`), reads which part the form has,
    // not what an empty box shows.
    use super::*;

    #[test]
    fn a_locked_box_shows_no_example() {
        assert_eq!(example(true, "Ada".into()), "Ada");
        assert_eq!(example(false, "Ada".into()), "");
    }

    #[test]
    fn a_locked_box_is_drawn_only_for_a_person_who_exists() {
        assert!(drawn(true, true) && drawn(true, false));
        assert!(drawn(false, true) && !drawn(false, false));
    }
}
