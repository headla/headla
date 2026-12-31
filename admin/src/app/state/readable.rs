//! The one rule for every place that picks a field to show (columns, the phone status, the title, sort, filter): only fields the person may
//! read (issue #586).

use super::{CollectionInfo, FieldInfo};

impl CollectionInfo {
    /// The fields the person may read, in the order of the collection.
    pub fn readable_fields(&self) -> impl Iterator<Item = &FieldInfo> {
        self.fields.iter().filter(|f| f.rights.read)
    }

    /// Is `name` a field the person may not read? (A name that is no field is not blocked.)
    pub fn is_blocked(&self, name: &str) -> bool {
        self.fields
            .iter()
            .any(|f| f.field == name && !f.rights.read)
    }
}
