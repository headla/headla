//! Built-in words in two directions (review of #239): the English words Headla writes are the source of every translation,
//! and a translation a reader sends back is saved as that English source, so it keeps following the reader's language.
//!
//! Closest tests: `i18n_tests.rs` (`built_in_role_names_follow_the_language_until_renamed`,
//! `system_field_help_follows_the_language_and_typed_help_stays`). They cannot be extended: that file is at the size limit of
//! 300 lines, and these tests are about the other direction (what is saved), not what is shown.

use super::*;
use crate::access::{Role, ANON_ROLE, AUTHENTICATED_ROLE};

fn english(key: &str) -> &'static str {
    super::super::message(ENGLISH, key).unwrap_or_default()
}

fn role(id: &str, name: &str, description: &str) -> Role {
    Role {
        id: id.into(),
        key: Some(id.into()),
        name: name.into(),
        description: description.into(),
        is_superuser: false,
        require_two_factor: false,
        admin_access: true,
        based_on: None,
        ip_allow: vec![],
    }
}

#[test]
fn the_english_messages_are_the_words_the_code_writes() {
    let admin = Role::administrator("x");
    assert_eq!(english("role-administrator-name"), admin.name);
    assert_eq!(english("role-administrator-description"), admin.description);
    assert_eq!(
        english("field-help-primary-key"),
        crate::model::Field::primary_key().help_text
    );
    assert_eq!(
        english("field-help-link-order"),
        crate::model::recipes::m2m::link_order().help_text
    );
}

#[test]
fn the_english_messages_are_the_words_the_database_seeds() {
    let dir = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../../migrations");
    let sql: String = std::fs::read_dir(&dir)
        .map(|d| {
            d.flatten()
                .filter_map(|f| std::fs::read_to_string(f.path()).ok())
                .collect()
        })
        .unwrap_or_default();
    let seeded = [
        format!("('anon', '{}', ", english("role-anon-name")),
        format!(
            "SET description = '{}' WHERE id = 'anon'",
            english("role-anon-description")
        ),
        format!(
            "('authenticated', '{}', '{}')",
            english("role-authenticated-name"),
            english("role-authenticated-description")
        ),
    ];
    for line in seeded {
        assert!(sql.contains(&line), "the migrations do not seed {line:?}");
    }
}

#[test]
fn translated_help_sent_back_is_saved_as_the_english_source() {
    let pk = english("field-help-primary-key");
    let arabic = field_help("ar", Some("field-help-primary-key"), pk);
    assert_ne!(arabic, pk);
    assert_eq!(field_help_source(pk, &arabic), pk);
    let link = english("field-help-link-order");
    let order = field_help("ar", Some("field-help-link-order"), link);
    assert_ne!(order, link);
    assert_eq!(field_help_source(link, &order), link);
    assert_eq!(
        field_help_source(pk, "Shown on the cover"),
        "Shown on the cover"
    );
    assert_eq!(field_help_source(pk, ""), "");
    // Review of #239: help a person types on a field of their own is theirs, even when it reads like a translated built-in.
    let size = "field-help-files-size";
    let bytes = field_help("ar", Some(size), english(size));
    assert_eq!(field_help_source("", &bytes), bytes);
    assert_eq!(field_help_source("Shown on the cover", &arabic), arabic);
    // Only the help of that very field is turned back: a field Headla made keeps another field's translated help as sent.
    assert_eq!(field_help_source(link, &arabic), arabic);
}

/// Issue #1240: which message is the help of a field comes from the field, not from its text. Closest test:
/// `translated_help_sent_back_is_saved_as_the_english_source` above; it is about the words of a help, this one about which
/// field has one.
#[test]
fn only_a_field_headla_makes_has_a_help_message() {
    use crate::model::types::{integer, string, uuid};
    let key = |collection: &str, name: &str, t| help_key(&named(collection), &Field::new(name, t));
    let made = |name: &str| Some(format!("field-help-{name}"));
    // The help of a key says who gives it: the server, or a person for a text key.
    assert_eq!(key("articles", "id", integer::TYPE), made("primary-key"));
    assert_eq!(key("articles", "id", uuid::TYPE), made("primary-key"));
    let given = made("primary-key-given");
    assert_eq!(key("articles", "id", string::TYPE), given);
    for t in ["number", "uuid4", "uuid7", "text"] {
        let pk = Field::primary_key_for(t);
        assert_eq!(made_help(&named("articles"), &pk), pk.help_text, "{t}");
    }
    for (name, english) in [
        ("storage", "Where the file is stored"),
        ("title", "What the library shows"),
        ("filename", "The name a download is saved under"),
        ("type", "What kind of file it is, read from its content"),
        ("size", "Bytes"),
        ("width", "Pixels, for a picture"),
        ("height", "Pixels, for a picture"),
        ("checksum", "SHA-256 of the bytes"),
        ("uploaded_by", "Who uploaded it"),
    ] {
        let own = files::definition::made(name).expect("Headla makes the field");
        assert_eq!(made_help(&named("files"), &own), english, "{name}");
        assert_eq!(made_help(&named("articles"), &own), "", "{name}");
        // A field a person made under that name (issue #1313): another type, one that is typed in, or one filled in by a kind.
        let mut others = [own.clone(), own.clone(), own];
        others[0].field_type = crate::model::types::json::TYPE;
        others[1].readonly = !others[1].readonly;
        others[2].kind = Some("date-updated".into());
        for other in &others {
            assert_eq!(made_help(&named("files"), other), "", "{name}: {other:?}");
        }
    }
    // Fields a person makes: the name of a field of `files` elsewhere, the name of a message, the order of something else.
    assert_eq!(key("articles", "size", integer::TYPE), None);
    assert_eq!(key("files", "pixels", integer::TYPE), None);
    assert_eq!(key("articles", "link_order", integer::TYPE), None);
    assert_eq!(key("articles", "link_order", uuid::TYPE), None);
    // With no message, a help is shown as it was saved, whatever it equals.
    let typed = english("field-help-primary-key");
    assert_eq!(field_help("ar", None, typed), typed);
}

/// Two collections and the junction between them as the recipe makes it, the last one of the model.
fn linked() -> (crate::model::Snapshot, Collection) {
    use crate::model::recipes::{kind, RelationRequest, Step};
    let mut snap = crate::model::Snapshot {
        collections: vec![named("articles"), named("tags")],
        ..Default::default()
    };
    let request = RelationRequest {
        collection: "articles".into(),
        related: "tags".into(),
        ..Default::default()
    };
    let plan = kind("m2m").map(|recipe| recipe.plan(&request, &snap));
    let steps = plan.expect("the recipe is there").expect("it plans").steps;
    let Some(Step::CreateCollection(junction)) = steps.into_iter().next() else {
        panic!("the first step makes the junction");
    };
    snap.collections.push(junction.clone());
    (snap, junction)
}

fn named(name: &str) -> Collection {
    Collection {
        collection: name.into(),
        ..Default::default()
    }
}

/// The rename of the field `old` of the junction of [`linked`].
fn field_renamed(old: &str, new: &str) -> crate::model::rename::Change {
    crate::model::rename::Change::Field {
        collection: "articles_tags".into(),
        old: old.into(),
        new: new.into(),
    }
}

/// Issue #1313: the order of the links has help only in a junction, and keeps it when the junction or a link in it is renamed.
/// Closest test: `only_a_field_headla_makes_has_a_help_message` above. It cannot be extended: with a junction as the recipe
/// makes it, it is longer than the 50-line limit.
#[test]
fn only_the_link_order_of_a_junction_has_a_help_message() {
    use crate::model::rename::{apply, Change};
    let (snap, junction) = linked();
    // Sent back translated, it is saved in English (`saved_help`), and in another collection it is a person's own.
    let link = junction.field("link_order").expect("it keeps the order");
    let arabic = field_help("ar", Some("field-help-link-order"), &link.help_text);
    assert_eq!(saved_help(&junction, link, &arabic), link.help_text);
    assert_eq!(saved_help(&named("articles"), link, &arabic), arabic);
    let order = |c: &Collection| help_key(c, c.field("link_order").expect("it keeps the order"));
    let key = Some("field-help-link-order".to_string());
    assert_eq!(order(&junction), key);
    let junction_renamed = Change::Collection {
        old: "articles_tags".into(),
        new: "labels".into(),
    };
    for change in [junction_renamed, field_renamed("tags_id", "tag")] {
        let after = apply(&snap, &change, None, 0);
        assert_eq!(after.collections.last().and_then(&order), key, "{change:?}");
    }
    // Two links are no junction while the same pair may be linked twice, and one link twice over is no pair of links.
    let mut orders = junction.clone();
    orders.indexes[0].unique = false;
    assert_eq!(order(&orders), None);
    let mut dated = junction.clone();
    dated.indexes[0].fields[1] = "link_order".into();
    assert_eq!(order(&dated), None);
    let mut wide = junction;
    wide.indexes[0].fields.push("link_order".into());
    assert_eq!(order(&wide), None);
}

/// Issue #1313, the stated limit of [`help_key`]: an order of the links that a person renamed while that was allowed (until
/// issue #1840) is no longer the order Headla writes, so every reader sees its help as it was saved. Closest test: `only_the_link_order_of_a_junction_has_a_help_message`
/// above, about the renames that keep the help translated. It cannot be extended: with this case it is longer than the 50-line
/// limit.
#[test]
fn a_renamed_link_order_keeps_its_help_as_it_was_saved() {
    use crate::model::rename::{apply, check};
    let (snap, junction) = linked();
    let change = field_renamed("link_order", "position");
    assert!(check(&snap, &change, 0).is_err(), "no longer allowed");
    let after = apply(&snap, &change, None, 0);
    let labels = after.collection("articles_tags").expect("it is there");
    let position = labels.field("position").expect("it has the new key");
    let key = help_key(labels, position);
    assert_eq!(key, None);
    let saved = english("field-help-link-order");
    assert_eq!(position.help_text, saved);
    assert_eq!(field_help("ar", key.as_deref(), &position.help_text), saved);
    // Before the rename the same reader has it in Arabic.
    let link = junction.field("link_order").expect("it keeps the order");
    let before = help_key(&junction, link);
    assert_ne!(field_help("ar", before.as_deref(), &link.help_text), saved);
}

#[test]
fn translated_built_in_role_words_sent_back_are_saved_as_the_english_source() {
    let anon = role(ANON_ROLE, "Anonymous", english("role-anon-description"));
    let (name, about) = role_words("ar", &anon);
    assert_eq!(role_source(&anon, RoleText::Name, &name), "Anonymous");
    assert_eq!(
        role_source(&anon, RoleText::Description, &about),
        anon.description
    );
    let signed_in = role(AUTHENTICATED_ROLE, "Signed in", "Every signed-in user");
    let arabic = role_words("ar", &signed_in).0;
    assert_eq!(
        role_source(&signed_in, RoleText::Name, &arabic),
        "Signed in"
    );
    assert_eq!(
        role_source(&anon, RoleText::Name, "Visitors"),
        "Visitors",
        "a new name a person types is theirs"
    );
    let own = role("own", "Writers", "");
    assert_eq!(
        role_source(&own, RoleText::Name, &name),
        name,
        "only a built-in role's words are turned back"
    );
}
