//! The rich text control: a formatted text edited in place (`contenteditable`) with an icon toolbar (`tools.rs`: bold, italic, headings
//! 2 to 4, lists, quote, link, clear formatting, undo and redo; each has a name shown as its tooltip). A link is made in a popover under
//! the Link button (`link.rs`), never in a browser dialog. The value is HTML. What the browser puts in the editable area is sent to the server,
//! which sanitises it with an allow list before it is stored (OWASP XSS Prevention Cheat Sheet: sanitise user-authored HTML with a
//! maintained library), and the editor shows only what the server stored. The toolbar is a WAI-ARIA `toolbar`; every button has a name
//! and keeps the selection (it does not take the focus on a press), and the editable area is a `textbox` that says it is multi-line.

use super::link::{form_for, LinkForm, LinkPanel};
use super::tools::{Action, Look, Tool, GROUPS};
use crate::components::icons;
use crate::i18n::{isolate, t, text};
use crate::platform::{editing, links};
use crate::util::unique_id;
use dioxus::prelude::*;

/// Tell the form what the area holds now: its HTML, or nothing when it holds no text.
fn report(id: &str, onchange: EventHandler<String>) {
    if let Some(html) = editing::html_of(id) {
        onchange.call(html);
    }
}

/// Dim Redo unless the browser has an edit to redo. The browser keeps the history of the area, so it is asked after every command and
/// every input (an undo or a redo fires an input too).
fn sync_redo(mut redo: Signal<bool>) {
    redo.set(editing::enabled("redo"));
}

/// Close the link form: a change is reported, and the focus and the selection go back to the text.
fn close_link(area: &str, mut link: Signal<Option<LinkForm>>, changed: bool, redo: Signal<bool>, onchange: EventHandler<String>) {
    link.set(None);
    if changed {
        report(area, onchange);
        sync_redo(redo);
    }
    links::return_to(area);
}

/// What a press of `tool` does: open or close the link form, or run its editing command on the selection.
fn run_tool(tool: Tool, area: &str, mut link: Signal<Option<LinkForm>>, redo: Signal<bool>, onchange: EventHandler<String>) {
    match tool.action {
        Action::Link if link.read().is_some() => close_link(area, link, false, redo, onchange),
        Action::Link => {
            links::remember(area);
            link.set(Some(form_for(links::found_link(), &links::selected_text())));
        }
        Action::Exec(cmd, arg) => {
            editing::exec(cmd, arg);
            sync_redo(redo);
            report(area, onchange);
        }
    }
}

/// One button of the toolbar: a browser editing command on the selection, or the link form under the Link button.
#[component]
fn ToolButton(tool: Tool, area: String, testid: String, onchange: EventHandler<String>, link: Signal<Option<LinkForm>>, redo: Signal<bool>) -> Element {
    let name = text(tool.name, &[]);
    let is_link = tool.action == Action::Link;
    // The Link button is pressed while its form is open; Redo is dimmed while there is nothing to redo.
    let open = is_link && link.read().is_some();
    let off = tool.id == "redo" && !redo();
    let panel_area = area.clone();
    rsx! {
        div { class: "rt-anchor",
            button {
                class: "btn btn-default btn-sm rt-tool icon-tip", r#type: "button", "aria-label": "{name}",
                "aria-pressed": if is_link { if open { "true" } else { "false" } },
                "data-testid": "{testid}-{tool.id}", disabled: off,
                // A press must not take the focus (and the selection) away from the text.
                onmousedown: move |e| e.prevent_default(),
                onclick: move |_| run_tool(tool, &area, link, redo, onchange),
                match tool.look {
                    Look::Letter(key) => rsx! { span { class: "rt-letter", "{text(key, &[])}" } },
                    Look::Icon(icon) => icons::icon(icon, 16),
                }
            }
            if open {
                if let Some(form) = link() {
                    LinkPanel {
                        testid: testid.clone(), form,
                        onclose: move |changed: bool| close_link(&panel_area, link, changed, redo, onchange),
                    }
                }
            }
        }
    }
}

/// The toolbar: its groups of buttons, a rule between the groups.
#[component]
fn Toolbar(label: String, area: String, testid: String, onchange: EventHandler<String>, link: Signal<Option<LinkForm>>, redo: Signal<bool>) -> Element {
    rsx! {
        div { class: "rt-toolbar", role: "toolbar", "aria-label": t!("controls-editor-formatting-for", label = isolate(&label)), "aria-controls": "{area}",
            for (gi, group) in GROUPS.iter().enumerate() {
                div { key: "{gi}", class: "rt-group", role: "group",
                    for tool in group.iter() {
                        ToolButton { key: "{tool.id}", tool: *tool, area: area.clone(), testid: testid.clone(), onchange, link, redo }
                    }
                }
            }
        }
    }
}

#[component]
pub fn RichEditor(
    value: String,
    onchange: EventHandler<String>,
    label: String,
    #[props(default)] placeholder: String,
    #[props(default)] testid: String,
    #[props(default)] disabled: bool,
) -> Element {
    let id = use_hook(|| unique_id("rich"));
    let link = use_signal(|| None::<LinkForm>);
    let redo = use_signal(|| false);
    let (mount_id, input_id, value_id) = (id.clone(), id.clone(), id.clone());
    // A value that comes after the area was drawn (the item loaded, a version restored) is shown too; the value the area itself
    // reported is already there, so typing is never undone (issue #270: a saved text came back empty).
    let given = value.clone();
    use_effect(use_reactive!(|(given,)| {
        let value = given;
        if editing::html_of(&value_id).unwrap_or_default() != value {
            editing::set_html(&value_id, &headla_core::sanitize_html(&value));
        }
    }));
    rsx! {
        // While the link form is open the area gets room under it, so the page can scroll the popover clear of the window bottom.
        div { class: if link.read().is_some() { "rt rt-open" } else { "rt" }, "data-testid": "{testid}",
            if !disabled {
                Toolbar { label: label.clone(), area: id.clone(), testid: testid.clone(), onchange, link, redo }
            }
            div {
                id: "{id}", class: "rt-area", role: "textbox", "aria-multiline": "true", "aria-label": "{label}",
                "data-placeholder": "{placeholder}", "data-testid": "{testid}-area",
                contenteditable: if disabled { "false" } else { "true" }, tabindex: "0",
                onmounted: move |_| {
                    editing::set_html(&mount_id, &headla_core::sanitize_html(&value));
                },
                oninput: move |_| {
                    sync_redo(redo);
                    report(&input_id, onchange);
                },
            }
        }
    }
}
