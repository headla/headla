//! Registries: a family of kinds (controls, formats, ...) held as a trait, one module per entry and one
//! list. A [`Registry`] is a value, so the server and the admin can each keep one, and an extension can
//! add entries later with [`Registry::with`]. The ids are the strings stored today, so no data changes.
//! The list of a built-in registry is generated from its folder (`headla-registry-build`): a new kind
//! is a new file and edits no existing one.

use std::fmt;

/// Something that can be in a registry.
pub trait Entry: Send + Sync + 'static {
    /// The id stored and sent in the API (`long-text`).
    fn id(&self) -> &'static str;

    /// Where the entry stands in the lists a person reads (low first, ties by id).
    fn order(&self) -> u16 {
        0
    }
}

/// The entry of a registry module (issue #532): its unit struct, its `pub static ENTRY` and its [`Entry`] with the id and,
/// when given, the order. Every layer of a kind (the core, the SQL, the admin view) writes its entry with it, so the same id
/// and order are not spelled out in full on each:
///
/// ```
/// headla_core::registry_entry! {
///     /// The many-to-many kind.
///     ManyToMany: "m2m", order 30
/// }
/// use headla_core::Entry;
/// assert_eq!((ENTRY.id(), ENTRY.order()), ("m2m", 30));
/// ```
#[macro_export]
macro_rules! registry_entry {
    ($(#[$doc:meta])* $ty:ident: $id:literal $(, order $order:literal)? $(,)?) => {
        $(#[$doc])*
        #[derive(Debug)]
        pub struct $ty;

        pub static ENTRY: $ty = $ty;

        impl $crate::registry::Entry for $ty {
            fn id(&self) -> &'static str {
                $id
            }

            $(fn order(&self) -> u16 {
                $order
            })?
        }
    };
}

/// The entries of one family, sorted by [`Entry::order`] and then by id.
pub struct Registry<T: ?Sized + Entry + 'static> {
    entries: Vec<&'static T>,
}

impl<T: ?Sized + Entry + 'static> Registry<T> {
    /// A registry of `list`.
    pub fn new(list: Vec<&'static T>) -> Registry<T> {
        let mut entries = list;
        entries.sort_by_key(|e| (e.order(), e.id()));
        Registry { entries }
    }

    /// The entry with this id.
    pub fn get(&self, id: &str) -> Option<&'static T> {
        self.entries.iter().copied().find(|e| e.id() == id)
    }

    /// The ids, in order.
    pub fn ids(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.entries.iter().map(|e| e.id())
    }

    /// Every entry, in order.
    pub fn all(&self) -> &[&'static T] {
        &self.entries
    }

    /// The registry with one more entry (room for extensions).
    pub fn with(self, extra: &'static T) -> Registry<T> {
        let mut list = self.entries;
        list.push(extra);
        Registry::new(list)
    }

    /// The ids that more than one entry has: always empty in a sound registry (a test says so).
    pub fn duplicate_ids(&self) -> Vec<&'static str> {
        let mut seen = std::collections::BTreeSet::new();
        self.ids().filter(|id| !seen.insert(*id)).collect()
    }

    /// What keeps this registry from being the other half of `other` (the core's and the SQL's half of one family): the ids in only
    /// one of the two and the ids listed twice here, sorted. Empty when every entry has both halves.
    pub fn ids_apart_from<U: ?Sized + Entry + 'static>(
        &self,
        other: &Registry<U>,
    ) -> Vec<&'static str> {
        let mine: std::collections::BTreeSet<&str> = self.ids().collect();
        let theirs: std::collections::BTreeSet<&str> = other.ids().collect();
        let mut apart: Vec<&'static str> = mine.symmetric_difference(&theirs).copied().collect();
        apart.extend(self.duplicate_ids());
        apart.sort_unstable();
        apart
    }
}

impl<T: ?Sized + Entry + 'static> fmt::Debug for Registry<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.ids()).finish()
    }
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
