//! Activity: everything that changed, newest first. Open an entry to see who,
//! when, from where, the item it touched and the fields before and after in the
//! right panel.

mod columns;
mod details;
mod field_words;
mod file_words;
mod filters;
mod list;
mod rename;
mod rows;
mod system;
mod who;

pub use list::ActivityList;
pub use rows::row_of;
pub use who::named_by;

use crate::components::PageHead;
use crate::i18n::t;
use dioxus::prelude::*;

#[component]
pub fn ActivityPage() -> Element {
    rsx! {
        PageHead { icon: "clock", title: t!("common-activity"), subtitle: t!("activity-activity-every-change-made-through-admin") }
        ActivityList {}
    }
}
