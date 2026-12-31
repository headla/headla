//! What the signed-in person may do with the column of a field, as `/fields` says it (issue #577): read it, fill it in on a new item,
//! change it on a saved one. A field the admin did not read from the API (one it makes itself) may do everything.

use headla_wire::model::Field;

/// The rights of the person on one field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FieldRights {
    pub read: bool,
    pub create: bool,
    pub update: bool,
}

impl Default for FieldRights {
    fn default() -> FieldRights {
        FieldRights {
            read: true,
            create: true,
            update: true,
        }
    }
}

impl FieldRights {
    /// The rights `/fields` gives with the field.
    pub fn from_wire(f: &Field) -> FieldRights {
        FieldRights {
            read: f.can_read,
            create: f.can_create,
            update: f.can_update,
        }
    }

    /// Is the field in the form of a new item (`new`), or of a saved one? A new item shows what the person may fill in; a saved one
    /// what the person may read or change, so a field the person may write and not read is never left out.
    pub fn in_form(&self, new: bool) -> bool {
        if new {
            self.create
        } else {
            self.read || self.update
        }
    }

    /// May the person type into the field of a new item (`new`: needs `create`) or of a saved one (needs `update`)? The server refuses
    /// the save otherwise, so the form disables the control (issue #586).
    pub fn editable(&self, new: bool) -> bool {
        if new {
            self.create
        } else {
            self.update
        }
    }

    /// Does a save of a new item (`new`) or a saved one send the field (issue #589)? Only when the person may write it there, and a
    /// field the person may not read only when the person typed into it (`changed`), so a value the person never saw is kept.
    pub fn sent(&self, new: bool, changed: bool) -> bool {
        let may = if new { self.create } else { self.update };
        may && (self.read || changed)
    }
}
