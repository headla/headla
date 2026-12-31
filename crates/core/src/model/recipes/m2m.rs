//! The `m2m` recipe: a many-to-many. A junction collection holds one row for each link, with a field that points at each of the
//! two collections; the two collections themselves do not change.

use crate::model::id_types;
use super::{add_alias, existing, link, Plan, Recipe, RelationRequest, Step};
use crate::error::{ApiError, ApiResult};
use crate::model::index::index_name;
use crate::model::names::{fitted_key, hashed_name};
use crate::model::{check_collection_name, check_new_field, Collection, Field, Index, Snapshot};
use crate::presentation::Meta;

crate::registry_entry! {
    /// The many-to-many recipe.
    ManyToMany: "m2m", order 30
}

/// The hidden field of a junction that keeps the order its links were made in: a time-ordered UUID that Headla writes into each
/// new link (issue #286). The junction's own keys are random by default, so they can not give that order.
pub const LINK_ORDER: &str = "link_order";

/// Is `f` the `link_order` that Headla fills in, by its name, its type and its collection `c`, which has to be a junction? A field of
/// that name in any other collection is a person's own (issue #1840).
pub fn is_link_order(c: &Collection, f: &Field) -> bool {
    f.field == LINK_ORDER && f.field_type == crate::model::types::uuid::TYPE && is_junction(c)
}

/// Does Headla keep the order of the links of `c`: is it a junction with a `link_order` that Headla fills in?
pub fn has_link_order(c: &Collection) -> bool {
    c.field(LINK_ORDER).is_some_and(|f| is_link_order(c, f))
}

/// Refuse a rename of the `link_order` of a junction: Headla writes the order of new links by that name.
pub(crate) fn check_link_order_stays(c: &Collection, f: &Field) -> ApiResult<()> {
    if !is_link_order(c, f) {
        return Ok(());
    }
    Err(ApiError::invalid_payload(format!(
        "\"{LINK_ORDER}\" keeps the order of the links of \"{}\" and cannot be renamed.",
        crate::items::told(&c.collection)
    )))
}

/// Refuse to drop the index `name` when it is what makes `c` a junction and `c` has a `link_order`: without it Headla would write no order
/// into new links, and `POST /indexes` makes no unique index that would put it right (issue #1969).
pub fn check_pair_stays(c: &Collection, name: &str) -> ApiResult<()> {
    let mut left = c.clone();
    left.indexes.retain(|i| i.name != name);
    if !has_link_order(c) || has_link_order(&left) {
        return Ok(());
    }
    Err(ApiError::invalid_payload(format!(
        "This index makes \"{}\" a junction, so \"{LINK_ORDER}\" keeps the order of its links. Delete \"{LINK_ORDER}\" first.",
        crate::items::told(&c.collection)
    )))
}

/// Is `c` a junction as this recipe makes it: a unique index holds each pair of its two links once? Told by that and not by the
/// name, which may change.
pub fn is_junction(c: &Collection) -> bool {
    links_of(c).is_some()
}

/// The two links of `c`, when it is a junction as this recipe makes it.
fn links_of(c: &Collection) -> Option<[&Field; 2]> {
    let link = |name: &str| {
        c.field(name)
            .filter(|f| f.field_type.is_relation() && f.has_column())
    };
    let unique = c.indexes.iter().filter(|i| i.unique);
    linked_pair(unique.map(|i| i.fields.as_slice()), link)
}

/// The two links that make a collection a junction, from the fields of each of its `unique` indexes: the first index on exactly two
/// links. `link` answers the link of a key, None for a field that is none. The admin asks it of the collections it knows.
pub fn linked_pair<'a, T>(
    unique: impl IntoIterator<Item = &'a [String]>,
    link: impl Fn(&'a str) -> Option<T>,
) -> Option<[T; 2]> {
    unique.into_iter().find_map(|fields| match fields {
        [a, b] => Some([link(a)?, link(b)?]),
        _ => None,
    })
}

/// The two collections that `c` links, when it is a junction and names both.
fn linked_by(c: &Collection) -> Option<[String; 2]> {
    let [a, b] = links_of(c)?.map(|f| f.related_collection.clone());
    Some([a?, b?])
}

/// How many keys [`junction_key`] tries beside the plain one.
const MOST_TRIES: u32 = 100;

/// The key of the junction of `a` and `b` when the person gives none: `<a>_<b>` when that fits in a key, else the words cut to fit and a
/// hash of the two keys (issue #1857). A key that is the junction of two other collections is left out (`a_b` with `c` and `a` with `b_c`
/// read alike, and a junction keeps its key when one of its two collections is renamed): then the hash of the two keys and a number.
/// `linked_by` answers which two collections the collection of a key links, None when there is none or it is no junction.
pub fn junction_key(a: &str, b: &str, linked_by: impl Fn(&str) -> Option<[String; 2]>) -> String {
    let of_others = |key: &String| linked_by(key).is_some_and(|ends| ends != [a, b]);
    let numbered = (2..MOST_TRIES).map(|n| hashed_name(&[a, b, &n.to_string()]));
    let hashed = std::iter::once_with(|| hashed_name(&[a, b]));
    let plain = fitted_key(&[a, b]);
    std::iter::once(plain.clone())
        .chain(hashed)
        .chain(numbered)
        .find(|key| !of_others(key))
        .unwrap_or(plain)
}

/// The key of the field of a junction that points at the collection `end`: `<end>_id`, cut to fit in a key.
pub fn link_key(end: &str) -> String {
    fitted_key(&[end, "id"])
}

/// The `link_order` of a new link: a time-ordered UUID, so later links sort after earlier ones.
#[cfg(feature = "server")]
pub fn new_link_order() -> crate::items::ColumnValue {
    crate::items::ColumnValue::Value(crate::items::Key::time_ordered().to_value().into())
}

/// The `link_order` field of a new junction.
pub(crate) fn link_order() -> Field {
    let mut f = Field::new(LINK_ORDER, crate::model::types::uuid::TYPE);
    f.set_hidden(true);
    f.readonly = true;
    f.help_text = crate::i18n::builtin::system_help("link-order");
    f
}

/// The two links of the junction, each checked as the new field of a collection that has the ones before it.
fn links(snap: &Snapshot, junction: &str, ends: [&str; 2], id_type: &str) -> ApiResult<Vec<Field>> {
    let mut fields = vec![Field::primary_key_for(id_type)];
    for end in ends {
        let field = link(&link_key(end), end)?;
        check_new_field(snap, junction, &fields, &field)?;
        fields.push(field);
    }
    fields.push(link_order());
    Ok(fields)
}

/// The ID type of the junction: the one asked for, else the default. A link is written without a key from the person, so the
/// junction has to make its own: a type whose keys are typed in (text) is refused (issue #509).
fn junction_id_type(req: &RelationRequest) -> ApiResult<String> {
    let requested = req.junction_id_type.as_deref().unwrap_or_default();
    let id_type = id_types::chosen(requested, id_types::DEFAULT)?;
    if id_types::of(&id_type).given_by_person() {
        return Err(ApiError::invalid_payload(format!(
            "A junction collection makes a key for each link, so its ID type can't be {id_type}."
        )));
    }
    Ok(id_type)
}

impl Recipe for ManyToMany {
    fn meta(&self) -> Meta {
        Meta {
            label: "Many-to-many",
            description: "Items of two collections link to each other through a junction collection that holds one row for each link.",
            icon: "git-merge",
        }
    }

    fn adds_field_to_owner(&self) -> bool {
        false
    }

    fn plan(&self, req: &RelationRequest, snap: &Snapshot) -> ApiResult<Plan> {
        let (a, b) = (req.collection.as_str(), req.related.as_str());
        existing(snap, a)?;
        existing(snap, b)?;
        if a == b {
            return Err(ApiError::invalid_payload(
                "A many-to-many needs two different collections.",
            ));
        }
        let default = junction_key(a, b, |key| linked_by(snap.collection(key)?));
        let junction = req
            .junction
            .as_deref()
            .map(str::trim)
            .filter(|j| !j.is_empty())
            .unwrap_or(&default);
        check_collection_name(snap, junction)?;
        let id_type = junction_id_type(req)?;
        let fields = links(snap, junction, [a, b], &id_type)?;
        // One row for each pair: the same two items can not be linked twice (issue #286).
        let pair = [link_key(a), link_key(b)];
        let indexes = vec![Index {
            name: index_name(junction, &pair),
            fields: pair.to_vec(),
            unique: true,
        }];
        let mut steps = vec![Step::CreateCollection(Collection {
            collection: junction.to_string(),
            id_type,
            icon: "link".into(),
            description: format!("Links {a} and {b}."),
            fields,
            indexes,
            ..Default::default()
        })];
        let wire = |f: &mut Field| {
            f.junction_collection = Some(junction.to_string());
            f.junction_field = Some(link_key(a));
            f.related_field = Some(link_key(b));
        };
        steps.extend(add_alias(snap, req, ("m2m", vec![]), wire)?);
        Ok(Plan { steps })
    }
}
