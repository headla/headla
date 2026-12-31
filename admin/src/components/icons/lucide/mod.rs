//! Lucide icons for collections: the set (loaded once from the admin's own
//! files), the icon component, and the icon and colour picker.

mod chrome;
mod colors;
mod icon;
mod picker;
mod set;

pub use icon::{icon, CollectionIcon, CollectionTile, Lucide};
pub use picker::{ColorPicker, IconPicker, LookPicker};
pub use set::IconSet;

use dioxus::prelude::*;

/// The icon set the app loaded, as it fills in. The app provides one (`AppState::provide`) and fetches the set into it
/// (`app/shell/icon_set.rs`); a [`Lucide`] icon and the pickers read it. Without one (a unit test) icons draw empty.
#[derive(Clone, Copy)]
pub struct LoadedIcons(pub Signal<Option<IconSet>>);

/// The icon set so far (nothing while it loads, or when the app provided none). Reading it follows the load.
pub fn loaded_icons() -> Option<IconSet> {
    try_use_context::<LoadedIcons>().and_then(|l| l.0.read().clone())
}
