//! How the item form words a field the person may not change, or may not read (issue #586): a locked field says why, and a box that
//! shows no stored value says what typing does, so no grey box is a mystery and no empty box has no hint.

use crate::app::state::FieldInfo;
use crate::i18n::t;
use crate::util::ended;
use crate::util::options::{put_text, read};

/// The options of the text controls that this module reads: the hint in the empty box.
#[derive(Default)]
struct Hint {
    placeholder: String,
}

headla_wire::json_read!(Hint {
    placeholder: default
});

/// The field as the form draws it. `read_only` is a page the person may only read (a notice above says so), so it adds nothing.
/// A field the person may not change gets the help text that says so, unless it has its own; a text box the person may type in gets a hint,
/// unless it has its own: on a saved item whose value the person may not read it says the value is not shown, else it says to type.
pub fn for_form(f: &FieldInfo, new: bool, read_only: bool) -> FieldInfo {
    let mut f = f.clone();
    let editable = f.rights.editable(new);
    if !editable && !read_only && f.help_text.trim().is_empty() {
        f.help_text = t!("items-item-field-locked");
    }
    // A value the person may write and not read (issue #1061): a new item says that nothing is shown back after the save; a saved item says the
    // stored value is not shown, and that typing replaces it. The explanation stays under the box (it stays when the person types).
    let write_only = editable && !read_only && !f.rights.read;
    if write_only {
        let note = if new {
            t!("items-item-field-write-only")
        } else {
            t!("items-item-field-hidden-value")
        };
        // The field's own help stays, and the note follows it: a select, a number or a date has no box hint to say it.
        f.help_text = match f.help_text.trim() {
            "" => note,
            // A help text often has no full stop: without one the two would read as one sentence.
            own => format!("{} {note}", ended(own)),
        };
    }
    let has_hint = !read::<Hint>(&f.control_options).placeholder.is_empty();
    if editable
        && !read_only
        && !has_hint
        && matches!(f.control.as_str(), "text" | "long_text" | "long-text")
    {
        let field = field_words(&f.title());
        let hint = if write_only {
            t!("items-item-field-type-here-write-only", field = field)
        } else {
            t!("items-item-field-type-here", field = field)
        };
        set_hint(&mut f, hint);
    }
    f
}

/// Why a field is shown as a locked value: one the project set to read-only is read-only for everyone; any other is locked by the person's
/// role (issue #1169).
pub fn read_only_reason(f: &FieldInfo) -> String {
    if f.formula.is_some() {
        t!("items-item-read-only-calculated")
    } else if f.locked_by_rule {
        t!("items-item-locked-now")
    } else if f.readonly {
        t!("items-item-read-only-project")
    } else {
        t!("items-item-read-only-role")
    }
}

/// The title of a field inside a sentence: "Reviewer note" reads "reviewer note"; a title with its own capitals (an acronym) is kept.
fn field_words(title: &str) -> String {
    let mut chars = title.chars();
    match chars.next() {
        Some(first) if !chars.clone().any(char::is_uppercase) => {
            first.to_lowercase().chain(chars).collect()
        }
        _ => title.to_string(),
    }
}

fn set_hint(f: &mut FieldInfo, hint: String) {
    put_text(&mut f.control_options, "placeholder", hint);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::state::{CollectionInfo, FieldRights};
    use crate::features::items::pages::item::live::{adjust, Live};

    fn field(read: bool, create: bool, update: bool) -> FieldInfo {
        FieldInfo {
            field: "note".into(),
            rights: FieldRights {
                read,
                create,
                update,
            },
            control: "text".into(),
            ..FieldInfo::default()
        }
    }

    // The closest test is `rows::tests::a_field_the_person_may_write_and_not_read_is_in_the_form`; it cannot be extended, because it
    // decides which fields are shown, and this words the ones that are.
    #[test]
    fn a_locked_field_says_why_and_a_hidden_value_says_what_typing_does() {
        let locked = for_form(&field(true, true, false), false, false);
        assert_eq!(locked.help_text, t!("items-item-field-locked"));
        assert!(
            for_form(&field(true, true, false), true, false)
                .help_text
                .is_empty(),
            "a new item may be typed in"
        );
        assert!(
            for_form(&field(true, true, false), false, true)
                .help_text
                .is_empty(),
            "a read-only page has its notice"
        );
        let own = FieldInfo {
            help_text: "Own help".into(),
            ..field(true, true, false)
        };
        assert_eq!(for_form(&own, false, false).help_text, "Own help");
        let hidden = for_form(&field(false, true, true), false, false);
        assert_eq!(
            hidden.help_text,
            t!("items-item-field-hidden-value"),
            "the explanation stays under the box"
        );
        assert!(!hidden.control_options["placeholder"].is_null());
        // Issue #1061: a new item says too that the value is not shown again, and its hint says so.
        let fresh = for_form(&field(false, true, true), true, false);
        assert_eq!(fresh.help_text, t!("items-item-field-write-only"));
        assert_eq!(
            fresh.control_options["placeholder"],
            "Enter note (not shown again)"
        );
        assert!(
            !for_form(&field(false, true, true), true, true).control_options["placeholder"]
                .as_str()
                .is_some_and(|p| p.contains("not shown")),
            "a read-only page has no typing"
        );
        let plain = for_form(&field(true, true, true), false, false);
        let hint = plain.control_options["placeholder"]
            .as_str()
            .unwrap_or_default();
        assert_eq!(
            hint, "Enter note",
            "the hint names the field and has no full stop"
        );
        let other = FieldInfo {
            control: "toggle".into(),
            ..field(true, true, true)
        };
        assert!(for_form(&other, false, false).control_options["placeholder"].is_null());
        assert!(
            for_form(&field(true, true, true), false, true).control_options["placeholder"]
                .is_null(),
            "a read-only page has no typing"
        );
    }

    // The closest test is `a_locked_field_says_why_and_a_hidden_value_says_what_typing_does`; it cannot take these cases, because it is at
    // the 60-line limit of a function.
    #[test]
    fn a_write_only_field_keeps_its_own_help_and_a_box_that_is_no_text_box_says_it_too() {
        let own_help = FieldInfo {
            help_text: "Own help".into(),
            ..field(false, true, true)
        };
        assert_eq!(
            for_form(&own_help, true, false).help_text,
            format!("Own help. {}", t!("items-item-field-write-only"))
        );
        let sentence = FieldInfo {
            help_text: "Own help?".into(),
            ..field(false, true, true)
        };
        assert_eq!(
            for_form(&sentence, true, false).help_text,
            format!("Own help? {}", t!("items-item-field-write-only")),
            "a finished sentence gets no second mark"
        );
        let picker = FieldInfo {
            control: "select".into(),
            ..field(false, true, true)
        };
        assert_eq!(
            for_form(&picker, false, false).help_text,
            t!("items-item-field-hidden-value")
        );
    }

    // The closest test is `a_locked_field_says_why_and_a_hidden_value_says_what_typing_does` (it words the help under a control); it cannot be
    // extended because it is at the 60-line limit and the reason is drawn on the lock mark of a read-only value instead.
    #[test]
    fn a_read_only_mark_gives_the_reason_of_its_lock() {
        let project = FieldInfo {
            readonly: true,
            ..field(true, true, true)
        };
        assert_eq!(read_only_reason(&project), "Read-only: set in the project");
        assert_eq!(
            read_only_reason(&field(true, true, false)),
            "Read-only for your role"
        );
        // A calculated field and a field a rule locks for now have reasons of their own, as `adjust` leaves them (issue #1324).
        let model = CollectionInfo {
            name: "sums".into(),
            ..CollectionInfo::default()
        };
        let live = Live {
            readonly: ["price".to_string()].into(),
            ..Live::default()
        };
        let calculated = FieldInfo {
            formula: Some("a + b".into()),
            ..field(true, true, false)
        };
        let calculated = adjust(calculated, &live, &model);
        assert_eq!(
            read_only_reason(&calculated),
            "Read-only: worked out from a formula"
        );
        let price = |update| {
            let f = FieldInfo {
                field: "price".into(),
                ..field(true, true, update)
            };
            for_form(&adjust(f, &live, &model), false, false)
        };
        let (open, shut) = (price(true), price(false));
        assert_eq!(read_only_reason(&open), "Locked right now.");
        assert_eq!(open.help_text, "Locked right now.");
        // A field the role may never change stays locked when the rule lets go: the mark and the help give the role's reason.
        assert_eq!(read_only_reason(&shut), "Read-only for your role");
        assert_eq!(shut.help_text, t!("items-item-field-locked"));
    }
}
