//! Server status (issue #341): the state of the database, the cache and the background jobs, as a page of its own (it is not a setting, so
//! it is not on the Settings page). It watches the server rather than sets the project up, so the hub lists it in its System group, beside
//! Background jobs (issue #342).

mod status;

use crate::components::PageHead;
use crate::i18n::t;
use dioxus::prelude::*;
use status::StatusCard;

#[component]
pub fn ServerPage() -> Element {
    rsx! {
        PageHead { icon: "server", title: t!("settings-server-title"), subtitle: t!("settings-server-about") }
        div { class: "card", "data-testid": "system-card", StatusCard {} }
    }
}
