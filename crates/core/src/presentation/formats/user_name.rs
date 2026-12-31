//! The `user-name` format (issue #393): the name of the person whose id a field holds (the `user_id` of an author), and their
//! email beside it if the format says so. The id is shown only in the values of a draft, for a person whom no email tells apart (issue #1936).

use crate::presentation::entry::prelude::*;

/// User name: also the email.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct UserNameOptions {
    pub show_email: bool,
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[option("show_email", "Show the email too", OptionKind::Bool(false))];

crate::presentation::entry::format_entry! {
    /// The `user-name` format.
    /// Not every id is a person, so a field shows a name only when the data model says so.
    UserName: "user-name", order 110,
    meta: ("Person's name", "The name of the person the field holds, found among the people who can sign in. Only the values of a draft show the ID, for a person whom no email tells apart.", "user"),
    types: &[T::Uuid],
    rank: |_, _| None,
    normalize: |options, _| normal_with::<UserNameOptions>(options, |_| Ok(())),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::formats;
    use serde_json::json;

    // The closest test is `related_item_title`'s own; it cannot be extended, because that format is for a link to an item and
    // this one for the id of a person, in a module of its own.
    #[test]
    fn a_person_id_shows_a_name_only_when_the_model_asks_and_the_email_is_optional() {
        let field = FieldCtx { field_type: T::Uuid, choices: &[] };
        assert_eq!(ENTRY.normalize(&Value::Null, &field), Ok(json!({"show_email": false})));
        assert_eq!(ENTRY.normalize(&json!({"show_email": true}), &field), Ok(json!({"show_email": true})));
        assert!(ENTRY.normalize(&json!({"show_id": true}), &field).is_err(), "an option that is not known is refused");
        assert_eq!(ENTRY.types(), &[T::Uuid]);
        assert!(formats::for_type(T::Uuid).iter().any(|f| f.id() == "user-name"));
        assert_ne!(formats::default_for(T::Uuid, false).id(), "user-name");
    }
}
