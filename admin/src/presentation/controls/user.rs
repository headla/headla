//! The `user` control (admin half, issue #393): a field that holds the id of a person who can sign in. It is the user picker of the
//! `users` feature: the people found by name or email, each shown by name; the form keeps the id of the one chosen.

use crate::features::users::UserPicker;
use crate::i18n::t;
use crate::presentation::shared::{labeled_for, Ctl, Offered};
use crate::util::options::read;
use crate::presentation::{ControlView, Gallery};
use dioxus::prelude::*;

/// The options of the `user` control.
#[derive(Default)]
struct Options {
    /// `everyone` offers every person, not only those the caller may see by role.
    offer: String,
}

headla_wire::json_read!(Options { offer: default });

headla_core::registry_entry! {
    /// The view of the `user` control.
    User: "user"
}

impl ControlView for User {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, options, disabled, testid, label, .. } = c.clone();
        // The people of the components gallery; the item form gives none, and the picker asks for them itself.
        let given = match options {
            Offered::Known(people) => Some(people),
            Offered::Loading | Offered::Failed(_) => None,
        };
        let everyone = read::<Options>(&f.control_options).offer == "everyone";
        let inner = rsx! { UserPicker { value, onchange, testid, label, disabled, required: f.required, given, everyone } };
        labeled_for(c, inner, VNode::empty())
    }

    fn holds_person(&self) -> bool {
        true
    }

    fn gallery(&self) -> Gallery {
        let (ada, bo) = (t!("controls-user-sample-ada"), t!("controls-user-sample-bo"));
        Gallery::control("user", "uuid", serde_json::json!("u-1")).items(&[("u-1", &ada), ("u-2", &bo)])
    }
}
