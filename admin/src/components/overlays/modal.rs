//! Modal dialogs and confirmations, following the WAI-ARIA Authoring Practices "Dialog (Modal)"
//! pattern: the dialog has a name (its title), focus moves into it when it opens, Tab and
//! Shift+Tab stay inside it, Escape closes it, and focus returns to what had it before.

use crate::components::icons;
use crate::i18n::t;
use crate::platform::focus::{focus, focus_dialog, keep_inside, remember};
use dioxus::prelude::*;

/// On open, focus goes into the dialog; on close, back to the element that had it.
fn use_dialog_focus(id: String) {
    let before = use_hook(remember);
    use_hook(move || {
        // After the dialog is drawn: its first field's control, or its close button when it has no field.
        spawn(async move {
            gloo_timers::future::sleep(std::time::Duration::ZERO).await;
            focus_dialog(&id);
        });
    });
    use_drop(move || before.restore());
}

/// While a dialog is busy its controls are off, so the focus goes to the dialog itself: the keyboard stays in it.
fn use_busy_focus(id: String, busy: bool) {
    use_effect(use_reactive!(|busy| if busy {
        focus(&id);
    }));
}

/// The keys of a modal dialog `id`: Escape closes it (and goes no further), Tab and Shift+Tab stay inside it.
pub fn dialog_keys(e: &KeyboardEvent, id: &str, on_close: EventHandler<()>) {
    match e.key() {
        Key::Escape => {
            e.stop_propagation();
            on_close.call(());
        }
        Key::Tab if keep_inside(id, e.modifiers().shift()) => e.prevent_default(),
        _ => {}
    }
}

#[component]
pub fn Modal(
    title: String,
    on_close: EventHandler<()>,
    children: Element,
    #[props(default)] testid: String,
    /// A sheet at the side of the page, as high as the window, in place of a dialog in the middle.
    #[props(default)]
    side: bool,
    /// A dialog in the middle of the window, up and down, not 5 % from the top (a short dialog that asks one thing).
    #[props(default)]
    centered: bool,
    /// A sheet whose body holds sections with headings of their own: its title is larger and semibold, above them.
    #[props(default)]
    sections: bool,
    /// Something runs that the dialog waits for: the close button is off, and Escape and a click beside the dialog do nothing.
    #[props(default)]
    busy: bool,
) -> Element {
    let id = if testid.is_empty() {
        "modal".to_string()
    } else {
        format!("dialog-{testid}")
    };
    let (title_id, key_id) = (format!("{id}-title"), id.clone());
    use_dialog_focus(id.clone());
    use_busy_focus(id.clone(), busy);
    let close = use_callback(move |()| {
        if !busy {
            on_close.call(());
        }
    });
    rsx! {
        div { class: if side { "overlay side" } else if centered { "overlay centered" } else { "overlay" }, onclick: move |_| close(()),
            div {
                id: "{id}",
                class: match (side, sections) { (true, true) => "modal side sections", (true, false) => "modal side", _ => "modal" },
                role: "dialog",
                "aria-modal": "true",
                "aria-labelledby": "{title_id}",
                tabindex: "-1",
                "data-testid": "{testid}",
                onclick: move |e| e.stop_propagation(),
                onkeydown: move |e| dialog_keys(&e, &key_id, close),
                div { class: "modal-head",
                    h2 { id: "{title_id}", "{title}" }
                    button {
                        class: "btn btn-default icon-btn modal-close",
                        r#type: "button",
                        "aria-label": t!("components-modal-close"),
                        disabled: busy,
                        onclick: move |_| close(()),
                        {icons::icon("x", 16)}
                    }
                }
                div { class: "modal-body", {children} }
            }
        }
    }
}

#[component]
pub fn Confirm(
    title: String,
    text: String,
    confirm_label: String,
    on_confirm: EventHandler<()>,
    on_close: EventHandler<()>,
    /// What the action loses, one line each (shown as a list under the text).
    #[props(default)]
    losses: Vec<String>,
) -> Element {
    rsx! {
        Modal { title, on_close, testid: "confirm-modal",
            p { style: "margin:0", "{text}" }
            if !losses.is_empty() {
                ul { class: "confirm-losses", "data-testid": "confirm-losses",
                    for line in losses.iter() { li { key: "{line}", "{line}" } }
                }
            }
            div { class: "modal-foot",
                button { class: "btn btn-default", "data-testid": "confirm-no", onclick: move |_| on_close.call(()), {t!("common-cancel")} }
                button { class: "btn btn-danger-filled", "data-testid": "confirm-yes", onclick: move |_| on_confirm.call(()), "{confirm_label}" }
            }
        }
    }
}
