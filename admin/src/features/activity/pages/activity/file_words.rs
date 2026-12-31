//! What the panel shows of an entry about a file: the uploader by name, and the fields only the server needs (where the bytes lie, their
//! checksum) filed away with the other fields Headla fills in itself (issue #2026).

use super::rows::who;
use crate::components::data_table::Change;
use headla_wire::activity::Entry;
use headla_wire::users::User;

/// Fields of a file that no person reads: they go to "Filled in automatically".
const SERVER_ONLY: [&str; 2] = ["storage", "checksum"];

/// The field that holds the id of the person who uploaded the file.
const UPLOADER: &str = "uploaded_by";

/// A person's id as their name; a dash (no value on that side) stays.
fn named(users: Option<&[User]>, side: &str) -> String {
    if side == "—" || side.is_empty() {
        side.to_string()
    } else {
        who(users, Some(side))
    }
}

/// Names the uploader and files away the server's fields of an entry about a file; any other entry is left as it is.
pub fn refine(a: &Entry, users: Option<&[User]>, all: &mut [Change]) {
    if a.collection != headla_core::files::COLLECTION {
        return;
    }
    for c in all.iter_mut() {
        if c.field == UPLOADER {
            c.before = named(users, &c.before);
            c.after = named(users, &c.after);
        }
        c.system |= SERVER_ONLY.contains(&c.field.as_str());
    }
    // Stable: the fields keep their order within each group.
    all.sort_by_key(|c| c.system);
}
