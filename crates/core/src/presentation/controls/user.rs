//! The `user` control: a field that holds the id of a person who can sign in (issue #393). The form offers the people by name,
//! found by their name or email, and stores the id of the one chosen.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup, BOX};

/// Who the form offers: the active people (the default), or everyone with an account.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Offer {
    #[default]
    Active,
    Everyone,
}

/// The options of the control.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UserOptions {
    pub offer: Offer,
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[option("offer", "People offered", OptionKind::Pick(&["active", "everyone"]))
    .note("Active people only, or everyone with an account: invited, suspended and archived people too. The person a field already holds is always shown.")];

impl Check for UserOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        Ok(())
    }
}

crate::presentation::entry::control_entry! {
    /// The `user` control. Not every id is a person, so a field is a user field only when the data model says so: it is never
    /// the default of a type.
    User: "user", order 176,
    meta: ("User", "A person who can sign in, found by name or email; the form shows the name and stores the id.", "user"),
    types: &[T::Uuid],
    rank: |_, _| None,
    normalize: |options, field| normal::<UserOptions>(options, field),
}

impl ControlScript for User {
    fn script(&self) -> Script {
        Script {
            setup: Setup::Person(T::Uuid),
            options: "{}",
            shows: BOX,
            entry: "",
            first: Sample { acts: &[Click(BOX), Type("admin"), Key("Enter")], shown: "Admin User", stored: "\"Admin User\"" },
            second: Sample { acts: &[Click(BOX), Type("mara"), Key("Enter")], shown: "Mara Lindqvist", stored: "\"Mara Lindqvist\"" },
            keys: Sample { acts: &[Key("Enter"), Type("mara"), Key("Enter")], shown: "Mara Lindqvist", stored: "\"Mara Lindqvist\"" },
            clear: &[Click("[data-testid={id}-clear]")],
            invalid: &[],
            invalid_in: &[],
            range: false,
            skip: &[
                ("retype", "a person is picked: the field itself takes no text"),
                ("paste", "a person is picked: the field itself takes no text"),
                ("invalid", "only the people offered can be picked"),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::controls;
    use serde_json::json;

    #[test]
    fn a_user_field_holds_an_id_and_is_never_the_default() {
        let field = FieldCtx { field_type: T::Uuid, choices: &[] };
        assert_eq!(ENTRY.normalize(&Value::Null, &field), Ok(json!({"offer": "active"})));
        assert_eq!(ENTRY.normalize(&json!({"offer": "everyone"}), &field), Ok(json!({"offer": "everyone"})));
        assert!(ENTRY.normalize(&json!({"offer": "admins"}), &field).is_err());
        assert!(ENTRY.normalize(&json!({"limit": 3}), &field).is_err(), "an option that is not known is refused");
        assert_eq!(ENTRY.types(), &[T::Uuid]);
        assert!(controls::for_type(T::Uuid).iter().any(|c| c.id() == "user"));
        assert_ne!(controls::default_for(T::Uuid, false).id(), "user", "an id is a person only when the model says so");
        // The model says so with a link to the users (issue #393 review): the field is then drawn with the picker and shown by name.
        let mut owner = crate::model::Field::new("owner", T::Uuid);
        owner.related_collection = Some("users".into());
        assert_eq!((owner.effective_control().id(), owner.effective_format().id()), ("user", "user-name"));
        owner.control = Some("text".into());
        assert_eq!(owner.effective_control().id(), "text", "a control that is set is kept");
        assert_ne!(crate::model::Field::new("token", T::Uuid).effective_control().id(), "user");
    }
}
