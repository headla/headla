//! The link form of the rich text control: an address, the words of the link and whether it opens in a new tab, in a popover under
//! the Link button (not a browser dialog). The address is checked with the rule the links of the admin use (`link_target`), and the
//! words default to the address. Apply makes the link, or changes the link the selection is in; Remove takes the link away and keeps
//! its words. Enter in one of the two boxes applies; on a button it does what the button does. Escape leaves the form and goes no
//! further: the panel that holds the item form stays open.

use crate::components::{Checkbox, TextField};
use crate::i18n::t;
use crate::platform::dom::scroll_to;
use crate::platform::events::{in_text_box, keep_key};
use crate::platform::focus::focus_selector;
use crate::platform::links;
use crate::platform::measure::under_parent;
use crate::platform::watch::{watch_resize, WindowWatch};
use std::cell::RefCell;
use std::rc::Rc;
use crate::platform::links::Link;
use crate::presentation::shared::values::link_target;
use dioxus::prelude::*;

/// What the form opens with: the link (an empty address for a new one) and whether the selection is already a link.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinkForm {
    pub link: Link,
    pub editing: bool,
}

/// The link made from what was typed; None when the address is not one a link may hold.
pub fn draft(address: &str, text: &str, new_tab: bool) -> Option<Link> {
    let href = link_target("", address)?;
    let words = text.trim();
    let text = if words.is_empty() { href.clone() } else { words.to_string() };
    Some(Link { href, text, new_tab })
}

/// What the form shows when it opens: the link the selection is in, or the selected words for a new one.
pub fn form_for(found: Option<Link>, selected: &str) -> LinkForm {
    match found {
        Some(link) => LinkForm { link, editing: true },
        None => LinkForm { link: Link { text: selected.trim().to_string(), ..Link::default() }, editing: false },
    }
}

/// Make the link from what the form holds: it is closed with the change, or the form says the address is not one.
fn submit(address: &str, words: &str, new_tab: bool, mut problem: Signal<bool>, onclose: EventHandler<bool>) {
    match draft(address, words, new_tab) {
        Some(link) if links::apply(&link) => onclose.call(true),
        _ => problem.set(true),
    }
}

/// A key in the form: Enter in a text box applies, Escape leaves the form (and is kept from the rest of the page).
fn on_key(e: &KeyboardEvent, apply: impl FnOnce(), onclose: EventHandler<bool>) {
    match e.key() {
        Key::Enter if in_text_box(e) => {
            e.prevent_default();
            apply();
        }
        Key::Escape => {
            e.prevent_default();
            keep_key(e);
            onclose.call(false);
        }
        _ => {}
    }
}

/// The buttons of the form, in the page's order: Cancel, then the main action on the right; Remove stands apart on the left.
#[component]
fn Actions(testid: String, editing: bool, onapply: EventHandler<()>, onclose: EventHandler<bool>) -> Element {
    let apply_label = if editing { t!("controls-editor-link-update") } else { t!("controls-editor-link-insert") };
    rsx! {
        div { class: "rt-link-actions",
            if editing {
                button { class: "btn btn-default btn-sm rt-link-remove", r#type: "button", "data-testid": "{testid}-link-remove",
                    onclick: move |_| onclose.call(links::unlink()), {t!("controls-editor-link-remove")} }
            }
            button { class: "btn btn-default btn-sm", r#type: "button", "data-testid": "{testid}-link-cancel", onclick: move |_| onclose.call(false), {t!("common-cancel")} }
            button { class: "btn btn-filled btn-sm", r#type: "button", "data-testid": "{testid}-link-apply", onclick: move |_| onapply.call(()), "{apply_label}" }
        }
    }
}

/// The popover of the link form, under the Link button. `onclose` says whether the link changed (true) or the form was left as it was (false).
#[component]
pub fn LinkPanel(testid: String, form: LinkForm, onclose: EventHandler<bool>) -> Element {
    let mut address = use_signal(|| form.link.href.clone());
    let mut words = use_signal(|| form.link.text.clone());
    let mut new_tab = use_signal(|| form.link.new_tab);
    let problem = use_signal(|| false);
    let first = format!("[data-testid={testid}-link-address]");
    let panel_id = format!("{testid}-link-panel");
    // The popover is brought into view first (with the margin its CSS gives), then its address box takes the focus.
    let panel_for_view = panel_id.clone();
    use_effect(move || {
        scroll_to(&panel_for_view);
        focus_selector(&first);
    });
    // The form opens under its Link button, inside the editor, not under the whole editor (#914).
    // It is measured again when the window changes size, so it stays at its button (the watch stops with the form).
    let panel_for_left = panel_id.clone();
    let mut at = use_signal(|| None::<f64>);
    let watch = use_hook(|| Rc::new(RefCell::new(None::<WindowWatch>)));
    use_effect(move || {
        at.set(under_parent(&panel_for_left, ".rt"));
        let id = panel_for_left.clone();
        *watch.borrow_mut() = watch_resize(move || at.set(under_parent(&id, ".rt")));
    });
    let apply = move |()| submit(&address(), &words(), new_tab(), problem, onclose);
    rsx! {
        div { class: "rt-link", id: "{panel_id}", role: "group", "aria-label": t!("controls-editor-link"), "data-testid": "{panel_id}",
            style: at().map(|start| format!("--rt-link-start:{start}px")),
            onkeydown: move |e| on_key(&e, || apply(()), onclose),
            TextField { label: t!("controls-editor-link-address"), value: address(), oninput: move |v: String| address.set(v), testid: "{testid}-link-address", placeholder: "https://" }
            TextField { label: t!("controls-editor-link-text"), value: words(), oninput: move |v: String| words.set(v), testid: "{testid}-link-text", placeholder: t!("controls-editor-link-text-hint") }
            Checkbox { label: t!("controls-editor-link-new-tab"), checked: new_tab(), onchange: move |v: bool| new_tab.set(v), testid: "{testid}-link-new-tab" }
            if problem() { p { class: "rt-link-problem", role: "alert", {t!("controls-editor-link-need-address")} } }
            Actions { testid: testid.clone(), editing: form.editing, onapply: apply, onclose }
        }
    }
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
