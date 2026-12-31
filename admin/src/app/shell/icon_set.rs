//! Fetch the Lucide icon set once, after sign-in, into the signal the components read (`components::lucide::LoadedIcons`).

use crate::app::state::AppState;
use crate::components::lucide::IconSet;
use dioxus::prelude::*;

/// Fetch the icon set once.
pub fn use_icon_set(st: AppState) {
    use_hook(move || {
        let mut set = st.lucide;
        spawn(async move {
            if let Ok(text) = crate::api::text("/admin/lucide/icons.json").await {
                if let Ok(parsed) = IconSet::parse(&text) {
                    set.set(Some(parsed));
                }
            }
        });
    });
}
