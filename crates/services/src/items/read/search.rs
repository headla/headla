//! Which fields of other collections a search goes through (issue #105): the related items of a link are searched by their title, but only when the
//! caller may read the related collection and its title column, so a search never matches through something the caller cannot see (the row policies
//! of the related collection apply in the database, as for every read).

use headla_access::{visible, Access};
use headla_core::items::search::Through;
use headla_core::model::types;
use headla_core::*;

/// The title field of a collection the way a person sees it: the one it names, else the first text field that is not hidden.
pub(crate) fn display_of(c: &Collection) -> Option<&Field> {
    let named = c.title_field.as_deref().and_then(|t| c.field(t));
    named.or_else(|| {
        c.fields
            .iter()
            .find(|f| f.field_type == types::string::TYPE && !f.hidden)
    })
}

/// The links of `seen` (the collection as the caller may read it) that a search goes through, with the field of the related collection that names
/// an item. A link is left out when its field is not searchable, when the caller may not read the related collection, or when its title field is not
/// one the caller may read, is not text, or is not searchable.
pub fn through(access: &Access, seen: &Collection, caller: &Caller) -> Vec<Through> {
    let links = seen
        .fields
        .iter()
        .filter(|f| f.searchable && f.has_column());
    links
        .filter_map(|f| {
            let related = access.collection(f.related_collection.as_deref()?)?;
            access
                .can(caller, &related.collection, "select")
                .then_some(())?;
            // The title is found in the whole collection, then it has to be a column the caller may read: a title they may not read is
            // never replaced by another column.
            let title = display_of(related)?;
            visible(&access.snap, related, caller, "select").field(&title.field)?;
            let text = [types::string::TYPE, types::text::TYPE].contains(&title.field_type);
            (text && title.searchable && !title.hidden).then(|| Through {
                field: f.field.clone(),
                collection: related.collection.clone(),
                display: title.field.clone(),
            })
        })
        .collect()
}
