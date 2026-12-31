//! The `user-name` format (admin half, issue #393): the name of the person whose id a field holds, read from the people of the
//! `users` feature (once for a whole list), with their email when the format says so. The id itself is shown only where a value
//! is about to go live and nothing else tells the person from another one.

use crate::features::users::{known_name, UserName as Name, UserToldApart};
use crate::presentation::shared::plain_cell;
use crate::presentation::{Cell, FormatView, Gallery};
use crate::util::options::read;
use dioxus::prelude::*;

/// The options of the `user-name` format.
#[derive(Default)]
struct Options {
    /// Write the email after the name.
    show_email: bool,
}

headla_wire::json_read!(Options { show_email: default });

headla_core::registry_entry! {
    /// The view of the `user-name` format.
    UserName: "user-name"
}

impl FormatView for UserName {
    fn cell(&self, c: &Cell) -> Element {
        let Some(id) = c.v.as_str().map(str::to_string) else {
            return plain_cell(c);
        };
        let show_email = read::<Options>(&c.f.format_options).show_email;
        rsx! { Name { id, show_email } }
    }

    fn exact(&self, c: &Cell) -> Element {
        match c.v.as_str() {
            Some(id) => rsx! { UserToldApart { id: "{id}" } },
            None => plain_cell(c),
        }
    }

    /// The full text of the cell: the name once the people are known, never the id.
    fn title(&self, c: &Cell) -> String {
        c.v.as_str().and_then(known_name).unwrap_or_default()
    }

    fn gallery(&self) -> Gallery {
        Gallery::format("user-name", "uuid", serde_json::json!("0190c5a0-0000-7000-8000-000000000001"))
    }
}
