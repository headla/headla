//! LockableButton: a small button that can be closed to the signed-in person (issue #1193). A closed one is disabled with a lock, and says
//! why beside it (under it on a phone); the button points to the reason with `aria-describedby`.

use crate::components::icons;
use dioxus::prelude::*;

#[component]
pub fn LockableButton(
    label: String,
    testid: String,
    /// Why the button is closed; none when it is open.
    why: Option<String>,
    onclick: EventHandler<()>,
) -> Element {
    let closed = why.is_some();
    let reason_id = format!("{testid}-reason");
    rsx! {
        div { class: "lockable-action",
            button { class: "btn btn-default btn-sm", r#type: "button", "data-testid": "{testid}", disabled: closed,
                "aria-describedby": closed.then(|| reason_id.clone()), onclick: move |_| onclick.call(()),
                if closed { {icons::icon("lock", 14)} }
                "{label}"
            }
            if let Some(why) = why { span { class: "locked-reason", id: "{reason_id}", "{why}" } }
        }
    }
}
