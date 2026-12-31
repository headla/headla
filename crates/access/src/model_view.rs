//! The data model as one caller may see it (issue #577). `model_view` is the only place that filters the model for a caller, and every
//! route that answers with collections, fields or relations goes through it (`crates/arch/src/model_routes.rs` checks the handlers).
//!
//! A field is shown when any of the caller's grants (read, create or update) covers its column, with the rights that say which of those
//! it may do; a field with none is left out. A shown field names no collection or column the caller may not see, in its links or in
//! the control options its control declares as field keys (issue #585). Whoever may read the
//! whole model (`headla:schema` select) sees all of it, with the rights its grants give, also fields no grant covers. Whoever just
//! changed the model sees the collection it wrote with only what its view shows and the fields the write made ([`written_view`],
//! issue #743), so a change that went through is never answered as refused and its answer shows no other hidden field.

use crate::columns::covers;
use crate::enforcer::Access;
use headla_core::i18n::builtin::help_key;
use headla_core::*;
use std::ops::Deref;

/// What a caller may do with the column of one field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FieldRights {
    pub read: bool,
    pub create: bool,
    pub update: bool,
}

impl FieldRights {
    /// May the caller do anything with the column?
    pub fn any(&self) -> bool {
        self.read || self.create || self.update
    }
}

/// One collection as a caller may see it: only made by [`model_view`]. It reads as the filtered collection.
#[derive(Debug, Clone)]
pub struct SeenCollection {
    model: Collection,
    rights: Vec<FieldRights>,
    /// The key of the help Headla writes for each field (`i18n::builtin::help_key`), told from the whole collection.
    help_keys: Vec<Option<String>>,
}

/// One field of a [`SeenCollection`] with the caller's rights on it.
#[derive(Debug, Clone, Copy)]
pub struct SeenField<'a> {
    field: &'a Field,
    rights: FieldRights,
    help_key: Option<&'a str>,
}

impl<'a> SeenField<'a> {
    /// The field, without the names the caller may not see.
    pub fn field(&self) -> &'a Field {
        self.field
    }

    /// What the caller may do with its column.
    pub fn rights(&self) -> FieldRights {
        self.rights
    }

    /// The key of the help Headla writes for the field; None for a field a person made. It is the same for every caller: the
    /// links that make a collection a junction may be hidden from this one (issue #1313).
    pub fn help_key(&self) -> Option<&'a str> {
        self.help_key
    }
}

impl SeenCollection {
    /// The fields the caller sees, in order, each with its rights.
    pub fn fields(&self) -> impl Iterator<Item = SeenField<'_>> {
        self.model
            .fields
            .iter()
            .zip(self.rights.iter().copied())
            .zip(&self.help_keys)
            .map(|((field, rights), help_key)| SeenField {
                field,
                rights,
                help_key: help_key.as_deref(),
            })
    }

    /// One field the caller sees.
    pub fn seen_field(&self, name: &str) -> Option<SeenField<'_>> {
        self.fields().find(|f| f.field.field == name)
    }
}

impl Deref for SeenCollection {
    type Target = Collection;
    fn deref(&self) -> &Collection {
        &self.model
    }
}

/// The collections `caller` may see, in the order of the model: a collection is seen when the caller may read, create or update its
/// items, or may read the whole model.
pub fn model_view(access: &Access, caller: &Caller) -> Vec<SeenCollection> {
    let lens = Lens {
        access,
        caller,
        whole: access.can(caller, "headla:schema", "select"),
        wrote: None,
    };
    access
        .collections
        .iter()
        .filter(|c| lens.sees_collection(&c.collection))
        .map(|c| lens.collection(c))
        .collect()
}

/// The collection `coll` as `caller` sees it after changing the model with `privilege` (`insert` or `update`) on `headla:schema`
/// (issue #743): the caller's model view of it, plus the fields an `insert` `named` (the fields it made, whose keys the caller chose),
/// each with the caller's rights. An `update` names nothing, so naming an existing field never shows it (review of #743). The
/// collection is answered even to a caller that may not read the model; a field neither seen nor named is left out, also from the
/// title field and the indexes. None when the caller holds no such privilege or the collection does not exist.
pub fn written_view(
    access: &Access,
    caller: &Caller,
    coll: &str,
    privilege: &str,
    named: &[&str],
) -> Option<SeenCollection> {
    let lens = Lens {
        access,
        caller,
        whole: access.can(caller, "headla:schema", "select"),
        wrote: access
            .can(caller, "headla:schema", privilege)
            .then_some((coll, if privilege == "insert" { named } else { &[] })),
    };
    lens.wrote?;
    access.collection(coll).map(|c| lens.collection(c))
}

/// The privileges a field's rights are made of: read, create, update.
pub(crate) const USES: [&str; 3] = ["select", "insert", "update"];

/// One caller looking at the model.
struct Lens<'a> {
    access: &'a Access,
    caller: &'a Caller,
    /// The caller may read the whole model.
    whole: bool,
    /// The collection the caller just wrote, with the fields the write named.
    wrote: Option<(&'a str, &'a [&'a str])>,
}

impl Lens<'_> {
    /// What the caller may do with the column `field` of `coll`: the privilege on the collection (deny beats allow) and a column
    /// grant that covers the column.
    fn rights(&self, coll: &str, field: &str) -> FieldRights {
        let may = |privilege: &str| covers(self.access, self.caller, (coll, privilege), field);
        let [read, create, update] = USES.map(may);
        FieldRights {
            read,
            create,
            update,
        }
    }

    /// Did the caller just write `coll`?
    fn wrote(&self, coll: &str) -> bool {
        self.wrote.is_some_and(|(c, _)| c == coll)
    }

    /// Did the write name `field` of `coll`?
    fn named(&self, coll: &str, field: &str) -> bool {
        self.wrote
            .is_some_and(|(c, named)| c == coll && named.contains(&field))
    }

    /// May the caller see `coll`? A link to a system collection is covered by the grants on its resource (`users` by
    /// `headla:users`), the same object the rest of the access code checks.
    fn sees_collection(&self, coll: &str) -> bool {
        let object = headla_core::access::resources::object_of(coll);
        self.whole
            || self.wrote(coll)
            || USES.iter().any(|p| self.access.can(self.caller, object, p))
    }

    fn sees_field(&self, coll: &str, field: &str) -> bool {
        self.whole
            || self.named(coll, field)
            || (self.sees_collection(coll) && self.rights(coll, field).any())
    }

    /// `c` with the fields the caller sees, the title field and the indexes made of those only.
    fn collection(&self, c: &Collection) -> SeenCollection {
        let (fields, rights): (Vec<Field>, Vec<FieldRights>) = c
            .fields
            .iter()
            .map(|f| (f, self.rights(&c.collection, &f.field)))
            .filter(|(f, r)| self.whole || r.any() || self.named(&c.collection, &f.field))
            .map(|(f, r)| (self.cleaned(&c.collection, f), r))
            .unzip();
        let help_keys = fields.iter().map(|f| help_key(c, f)).collect();
        let mut model = Collection {
            fields,
            ..c.clone()
        };
        let names: Vec<String> = model.fields.iter().map(|f| f.field.clone()).collect();
        let shown = |name: &String| names.contains(name);
        model.title_field = model.title_field.take().filter(shown);
        model.indexes.retain(|i| i.fields.iter().all(shown));
        SeenCollection {
            model,
            rights,
            help_keys,
        }
    }

    /// `f` of `coll` without the names of collections and columns the caller may not see: the far end of a link
    /// (`related_collection`), the back-pointing column of a one-to-many (`related_field`), the junction of a many-to-many with its two
    /// columns, and the control options that name a field ([`Lens::drop_hidden_options`]). A link that loses its far end loses the formula
    /// and `set` rules it was saved with before they were refused.
    fn cleaned(&self, coll: &str, f: &Field) -> Field {
        let mut f = f.clone();
        self.drop_hidden_options(coll, &mut f);
        // A link to the users that loses its name below keeps the picker and the person's name (issue #586), not a raw id.
        let unseen = |c: &String| !self.sees_collection(c);
        let loses_name = f.related_collection.as_ref().is_some_and(unseen);
        if loses_name {
            // Without the name it reads as a plain uuid, and a form would work out a value the server ignores (issue #1438).
            headla_core::items::rules::drop_idle_values(&mut f);
        }
        if loses_name && headla_core::users::link::points_at_users(&f) {
            let (control, format) = (f.effective_control().id(), f.effective_format().id());
            f.control.get_or_insert_with(|| control.into());
            f.format.get_or_insert_with(|| format.into());
        }
        let far = f
            .junction_collection
            .clone()
            .or_else(|| f.related_collection.clone());
        let column_of = |coll: &Option<String>, col: &String| {
            coll.as_deref().is_some_and(|c| self.sees_field(c, col))
        };
        f.related_field = f.related_field.take().filter(|c| column_of(&far, c));
        let junction = f.junction_collection.clone();
        f.junction_field = f.junction_field.take().filter(|c| column_of(&junction, c));
        let seen = |c: &String| self.sees_collection(c);
        f.junction_collection = f.junction_collection.take().filter(seen);
        f.related_collection = f.related_collection.take().filter(seen);
        f
    }

    /// Leaves out each option of the control of `f` that names a field of `coll` the caller may not see, with the options that go
    /// with it (issue #585). The answer then gives their defaults, as if they were never set.
    fn drop_hidden_options(&self, coll: &str, f: &mut Field) {
        let control = f.effective_control();
        let Some(options) = f.control_options.as_object_mut() else {
            return;
        };
        for named in control.field_options() {
            let hidden = options
                .get(named.key)
                .and_then(|v| v.as_str())
                .is_some_and(|key| !self.sees_field(coll, key));
            if hidden {
                options.remove(named.key);
                named.with.iter().for_each(|k| {
                    options.remove(*k);
                });
            }
        }
    }
}

#[cfg(test)]
#[path = "model_view_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "model_view_option_tests.rs"]
mod option_tests;

#[cfg(test)]
#[path = "model_view_written_tests.rs"]
mod written_tests;
