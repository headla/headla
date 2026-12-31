//! The collections of Headla itself, and what each is called in the activity: one list that the link of an entry, the Collection column
//! and the panel all read, so a new system collection is one line here (issue #438). `crates/arch/tests/activity_names.rs` fails for a
//! collection the server logs that has no line (issue #1241), and for a line whose name a collection of a project could have (issue #1315).

use crate::i18n::{key, text};

/// A system collection's key and the message that names it. The macro marks each message as used for `crates/arch/tests/messages.rs`.
pub const SYSTEM: [(&str, &str); 15] = [
    ("users", key!("common-users")),
    ("roles", key!("common-roles")),
    ("collections", key!("common-collections")),
    ("fields", key!("common-fields")),
    ("relations", key!("common-relations")),
    ("indexes", key!("common-indexes")),
    ("access_policies", key!("common-access-policies")),
    ("row_policies", key!("common-row-policies")),
    ("grants", key!("common-permissions")),
    ("settings", key!("common-settings")),
    ("project", key!("common-project")),
    ("sessions", key!("common-sessions")),
    ("api_tokens", key!("common-api-tokens")),
    ("webhooks", key!("common-webhooks")),
    ("jobs", key!("common-jobs")),
];

/// Is `collection` one of Headla's own (its entries are not items of a content collection)?
pub fn is_system(collection: &str) -> bool {
    SYSTEM.iter().any(|(key, _)| *key == collection)
}

/// The readable name of a system collection, in the language of the admin; `None` for a collection of the person's own.
pub fn system_name(collection: &str) -> Option<String> {
    words_in(&SYSTEM, collection)
}

/// One thing of a system collection whose items are known by an id and no name, in the middle of a sentence ("a user"). The other system
/// collections name their items by a key or a word, which the sentence says.
const ONE: [(&str, &str); 8] = [
    ("users", key!("activity-activity-one-user")),
    ("roles", key!("activity-activity-one-role")),
    (
        "access_policies",
        key!("activity-activity-one-access-policy"),
    ),
    ("row_policies", key!("activity-activity-one-row-policy")),
    ("grants", key!("activity-activity-one-permission")),
    ("api_tokens", key!("activity-activity-one-api-token")),
    ("webhooks", key!("activity-activity-one-webhook")),
    ("jobs", key!("activity-activity-one-job")),
];

/// The words of [`ONE`] for `collection`; None for any other.
pub fn one_of(collection: &str) -> Option<String> {
    words_in(&ONE, collection)
}

/// The words `list` has for `collection`, in the language of the admin.
fn words_in(list: &[(&str, &str)], collection: &str) -> Option<String> {
    let found = list.iter().find(|(key, _)| *key == collection);
    found.map(|(_, message)| text(message, &[]))
}
