//! Rules for collection and field names, and for new fields.

use super::system::is_reserved;
use super::{AliasKind, Field, KeyAlias, Snapshot};
use crate::error::{ApiError, ApiResult};
use crate::items::{check_default, told};
use crate::presentation::check_field;

/// The most characters of the key of a collection or a field: as many as PostgreSQL keeps of the name of a table or a column. It cuts a
/// longer one without an error, so two keys could become one name (issue #1857).
pub const MAX_KEY_LEN: usize = 63;
/// The most characters of the label of a collection or a field, and of the name of a role, an access policy or a row policy.
pub const MAX_LABEL_LEN: usize = 100;
/// The most characters of what one item of a collection is called, and of what several are.
pub const MAX_NOUN_LEN: usize = 40;
/// The most characters of a folder of the sidebar.
pub const MAX_FOLDER_LEN: usize = 60;
/// The most characters of a section heading of the item form.
pub const MAX_SECTION_LEN: usize = 80;

/// Lowercase letter first, then lowercase letters, digits or `_`; at most [`MAX_KEY_LEN`] characters.
pub fn valid_identifier(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_KEY_LEN
        && name
            .chars()
            .next()
            .map(|c| c.is_ascii_lowercase())
            .unwrap_or(false)
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// The name made of `parts`: their words, cut to fit in [`MAX_KEY_LEN`], and a hash of the exact parts, so names whose words read alike
/// (`a_b` + `c` and `a` + `b_c`) or share their start stay apart.
pub(super) fn hashed_name(parts: &[&str]) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in parts.iter().flat_map(|p| p.bytes().chain([0])) {
        hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
    }
    let base: String = parts.join("_").chars().take(MAX_KEY_LEN - 9).collect();
    format!("{base}_{hash:08x}")
}

/// The key made of `parts`: their words when these fit in a key, else [`hashed_name`].
pub(super) fn fitted_key(parts: &[&str]) -> String {
    let words = parts.join("_");
    if words.len() <= MAX_KEY_LEN {
        words
    } else {
        hashed_name(parts)
    }
}

/// A new field for `coll`: valid name, not taken, relation target exists, default valid.
pub fn check_new_field(
    snap: &Snapshot,
    coll: &str,
    existing: &[Field],
    f: &Field,
) -> ApiResult<()> {
    if !valid_identifier(&f.field) {
        return Err(ApiError::invalid_payload(
            "Field names use lowercase letters, digits and underscores, and start with a letter.",
        ));
    }
    if existing.iter().any(|e| e.field == f.field) {
        return Err(ApiError::not_unique(format!(
            "Field \"{}\" already exists.",
            f.field
        )));
    }
    if let Some(a) = snap
        .aliases
        .iter()
        .find(|a| a.kind == AliasKind::Field && a.collection == coll && a.old_key == f.field)
    {
        return Err(held_by_alias(&f.field, a));
    }
    if f.field_type.is_relation() {
        let rel = f.related_collection.as_deref().unwrap_or("");
        if snap.collection(rel).is_none() && rel != coll {
            return Err(ApiError::invalid_payload(format!(
                "A relation field needs an existing related collection (got \"{rel}\").",
                rel = told(rel)
            )));
        }
    }
    crate::users::link::check(f)?;
    if !f.has_column()
        && crate::model::relations::of(f)
            .and_then(|k| k.link(f))
            .is_none()
    {
        return Err(ApiError::invalid_payload(
            "A one-to-many or many-to-many field is made together with its relation, not on its own.",
        ));
    }
    check_default(coll, f)?;
    super::index::check_flag(f)?;
    crate::search::words::check(f)?;
    check_field(f).map(|_| ())
}

/// A name for a new collection: valid identifier, not taken, not reserved.
pub fn check_collection_name(snap: &Snapshot, name: &str) -> ApiResult<()> {
    check_collection_key(snap, name)?;
    not_an_old_key(snap, name)
}

/// `files`, the one system collection that is kept as the project's are: Headla makes it, and an import of a model that has it makes it
/// again in a project that lost it. Its name is reserved for exactly this, and must not be taken.
pub fn check_system_collection(snap: &Snapshot, name: &str) -> ApiResult<()> {
    check_free(snap, name, name != crate::files::COLLECTION)?;
    not_an_old_key(snap, name)
}

/// The name is not an old key that still works.
fn not_an_old_key(snap: &Snapshot, name: &str) -> ApiResult<()> {
    match snap
        .aliases
        .iter()
        .find(|a| a.kind == AliasKind::Collection && a.old_key == name)
    {
        Some(a) => Err(held_by_alias(name, a)),
        None => Ok(()),
    }
}

/// A key that an old key still works for is not free: a request that names it would be read as the renamed one.
pub(crate) fn held_by_alias(key: &str, a: &KeyAlias) -> ApiError {
    ApiError::not_unique(format!(
        "\"{key}\" is the old key of \"{}\" and still works for a while.",
        a.new_key
    ))
}

/// A name a collection may have, and that no collection and nothing reserved holds (old keys are not looked at).
pub(crate) fn check_collection_key(snap: &Snapshot, name: &str) -> ApiResult<()> {
    if !valid_identifier(name) {
        return Err(ApiError::invalid_payload(
            "Collection names use lowercase letters, digits and underscores, and start with a letter.",
        ));
    }
    check_free(snap, name, is_reserved(name))
}

/// No collection has the name, and it is not `reserved`.
fn check_free(snap: &Snapshot, name: &str, reserved: bool) -> ApiResult<()> {
    if reserved || snap.collection(name).is_some() {
        return Err(ApiError::not_unique(format!(
            "Collection \"{name}\" already exists or is reserved."
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Collection, FieldType};
    use serde_json::json;

    fn snap() -> Snapshot {
        Snapshot {
            collections: vec![Collection {
                collection: "authors".into(),
                fields: vec![Field::primary_key()],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_field_with_no_column_is_only_made_with_its_relation() {
        let mut tags = Field::new("tags", FieldType::M2m);
        tags.related_collection = Some("authors".into());
        let refused = check_new_field(&snap(), "authors", &[Field::primary_key()], &tags);
        assert!(matches!(refused, Err(ApiError::InvalidPayload(m)) if m.contains("relation")));
        tags.junction_collection = Some("authors_authors".into());
        tags.junction_field = Some("a_id".into());
        tags.related_field = Some("b_id".into());
        assert!(check_new_field(&snap(), "authors", &[Field::primary_key()], &tags).is_ok());
    }

    #[test]
    fn identifiers() {
        assert!(valid_identifier("site_settings2"));
        assert!(!valid_identifier("2fast"));
        assert!(!valid_identifier("Title"));
        assert!(!valid_identifier("a-b"));
        assert!(valid_identifier(&"a".repeat(63)));
        assert!(!valid_identifier(&"a".repeat(64)));
    }

    #[test]
    fn new_fields_are_checked() {
        let s = snap();
        let existing = vec![Field::primary_key(), Field::new("title", FieldType::String)];
        let dup = Field::new("title", FieldType::Text);
        assert!(matches!(
            check_new_field(&s, "articles", &existing, &dup),
            Err(ApiError::NotUnique(_))
        ));
        let mut rel = Field::new("author", FieldType::M2o);
        rel.related_collection = Some("nobody".into());
        assert!(check_new_field(&s, "articles", &existing, &rel).is_err());
        rel.related_collection = Some("authors".into());
        assert!(check_new_field(&s, "articles", &existing, &rel).is_ok());
        // A uuid may point at the users (issue #393 review), and only a uuid, and at nothing else that is not a relation.
        let mut owner = Field::new("owner", FieldType::Uuid);
        owner.related_collection = Some("users".into());
        assert!(check_new_field(&s, "articles", &existing, &owner).is_ok());
        owner.related_collection = Some("authors".into());
        assert!(
            matches!(check_new_field(&s, "articles", &existing, &owner), Err(ApiError::InvalidPayload(m)) if m.contains("users"))
        );
        let mut named = Field::new("owner_name", FieldType::String);
        named.related_collection = Some("users".into());
        assert!(
            check_new_field(&s, "articles", &existing, &named).is_err(),
            "the id of a person is a uuid"
        );
        let mut views = Field::new("views", FieldType::Integer);
        views.default_value = json!("lots");
        assert!(check_new_field(&s, "articles", &existing, &views).is_err());
    }

    #[test]
    fn collection_names() {
        let s = snap();
        // Every system collection, not only the ones with a table of that name (issues #1315 and #1378).
        for (name, _) in crate::model::system::SYSTEM_COLLECTIONS {
            assert!(
                matches!(check_collection_name(&s, name), Err(ApiError::NotUnique(m)) if m.contains("reserved")),
                "{name}"
            );
        }
        assert!(check_collection_name(&s, "projects").is_ok());
        assert!(check_collection_name(&s, "authors").is_err());
        assert!(check_collection_name(&s, "headla_x").is_err());
        assert!(check_collection_name(&s, "Pages").is_err());
        assert!(check_collection_name(&s, "pages").is_ok());
        // Headla makes `files` itself, once; no other name goes in that way.
        assert!(check_system_collection(&s, "files").is_ok());
        assert!(check_system_collection(&s, "pages").is_err());
        assert!(check_system_collection(&s, "users").is_err());
        let mut with_files = snap();
        with_files.collections[0].collection = "files".into();
        assert!(check_system_collection(&with_files, "files").is_err());
    }
}
