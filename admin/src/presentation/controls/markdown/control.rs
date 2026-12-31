//! The Markdown control: a text area and what the text will look like, one at a time behind the Write and Preview tabs
//! (issue #267; the option `preview` turns the preview off). Ctrl+Alt+P (⌘⌥P) switches tab from anywhere in the field and
//! the change is announced; on a wide window a small menu puts the two side by side (off by default, `menu.rs`). The rules of
//! what shows are in `mode.rs`; the preview is drawn from elements, never from an HTML string (`view.rs`). The preview is a
//! region with a name, so it can be found; it is not announced on every keystroke.

use super::menu::{shortcut_sentence, SideBySide};
use super::mode::{first_tab, is_switch_event, panes, picked, switch, Said, Tab};
use super::view::MarkdownView;
use crate::components::{Tabs, Textarea};
use crate::i18n::{isolate, t};
use crate::platform::dom::autosize;
use crate::platform::focus::focus;
use crate::platform::keys::SWITCH_TAB;
use crate::presentation::shared::writing_hint;
use crate::util::options::read;
use dioxus::prelude::*;
use serde_json::Value;

/// The options of the `markdown` control.
#[derive(Default)]
struct Options {
    placeholder: String,
    /// The height of the text area in rows (8 when not set).
    rows: Option<u64>,
    /// Offer the preview (the default).
    preview: Option<bool>,
}

headla_wire::json_read!(Options {
    placeholder: default,
    rows,
    preview
});

impl Options {
    fn rows(&self) -> u32 {
        self.rows.map_or(8, |n| n as u32)
    }
}

/// A short guide to writing with the marks (it opens in a new tab).
const GUIDE: &str = "https://commonmark.org/help/";

/// The width from which the two panes can stand side by side (`.md-editor.with-preview`).
const BESIDE: u32 = 801;

/// The words that say which tab is shown now (for the live region).
fn said(what: Said) -> String {
    match what {
        Said::Text => t!("controls-markdown-showing-text"),
        Said::Preview => t!("controls-markdown-showing-preview"),
    }
}

/// The ids of a control's parts, from its test id.
struct Ids {
    prefix: String,
    text: String,
    write: String,
    preview: String,
}

fn ids(testid: &str) -> Ids {
    let prefix = format!("{testid}-tab");
    Ids {
        text: format!("{testid}-text"),
        write: format!("{prefix}-panel-write"),
        preview: format!("{prefix}-panel-preview"),
        prefix,
    }
}

/// The state of a control: the tab, side by side, what the live region says, where the focus goes after the shortcut.
#[derive(Clone, Copy)]
struct View {
    tab: Signal<String>,
    split: Signal<bool>,
    said: Signal<String>,
    focus_to: Signal<Option<Tab>>,
}

impl View {
    fn now(&self) -> Tab {
        Tab::of(&(self.tab)())
    }

    /// The shortcut: the other tab (leaving side by side), announced, with the focus on its pane.
    fn switch(mut self) {
        let next = switch(self.now());
        self.split.set(next.split);
        self.tab.set(next.tab.id().to_string());
        self.said.set(said(picked(next.tab.id()).1));
        self.focus_to.set(Some(next.tab));
    }
}

/// After the shortcut the keyboard focus moves to the pane now shown (the one it was in is hidden).
fn use_focus_after(view: View, ids: (String, String)) {
    let mut focus_to = view.focus_to;
    use_effect(move || {
        if let Some(tab) = focus_to() {
            focus(if tab == Tab::Write { &ids.0 } else { &ids.1 });
            focus_to.set(None);
        }
    });
}

/// What the panes are drawn from.
struct Panes {
    ids: Ids,
    label: String,
    value: String,
    testid: String,
    /// The tabs are on the page (the panes are tab panels).
    tabbed: bool,
    shown: (bool, bool),
}

/// The text area, in its pane (hidden, not taken away, while the preview shows: the caret and the scroll stay).
fn text_pane(p: &Panes, o: &Options, disabled: bool, onchange: EventHandler<String>) -> Element {
    let (label, testid) = (p.label.clone(), p.testid.clone());
    rsx! {
        div { id: "{p.ids.write}", class: "md-pane", hidden: !p.shown.0,
            role: if p.tabbed { Some("tabpanel") } else { None },
            "aria-labelledby": if p.tabbed { Some(format!("{}-item-write", p.ids.prefix)) } else { None },
            Textarea {
                value: p.value.clone(), oninput: onchange, id: p.ids.text.clone(), aria_label: "{label}", placeholder: writing_hint(&o.placeholder, disabled),
                rows: o.rows(), testid: "{testid}", disabled, readonly: disabled,
            }
        }
    }
}

/// The preview pane: the text drawn, or a short note while there is no text yet.
fn preview_pane(p: &Panes) -> Element {
    let testid = p.testid.clone();
    rsx! {
        section { id: "{p.ids.preview}", class: "md-preview", tabindex: "0", hidden: !p.shown.1,
            role: if p.tabbed { Some("tabpanel") } else { None },
            "aria-labelledby": if p.tabbed { Some(format!("{}-item-preview", p.ids.prefix)) } else { None },
            "aria-label": if p.tabbed { None } else { Some(t!("controls-control-preview-of", label = isolate(&p.label))) },
            if p.value.trim().is_empty() {
                p { class: "md-empty", "data-testid": "{testid}-preview-empty", {t!("controls-markdown-nothing-to-preview")} }
            } else {
                MarkdownView { text: p.value.clone(), testid: "{testid}-preview" }
            }
        }
    }
}

/// The row above the panes: the Write and Preview tabs (the shortcut is their tooltip) or, side by side, a heading over each
/// pane and the button that goes back to one at a time; on a wide window the menu at the end.
fn bar(p: &Panes, view: View, wide: bool) -> Element {
    let tabs = vec![("write".to_string(), t!("controls-markdown-write")), ("preview".to_string(), t!("common-preview"))];
    let mut said_now = view.said;
    let (testid, prefix) = (p.testid.clone(), p.ids.prefix.clone());
    let menu = rsx! { SideBySide { label: p.label.clone(), testid: testid.clone(), split: view.split, wide } };
    rsx! {
        div { class: if p.tabbed { "md-bar" } else { "md-bar md-bar-split" }, "data-testid": "{testid}-bar",
            if p.tabbed {
                div { class: "md-tabs-wrap", title: shortcut_sentence(),
                    Tabs { tabs, active: view.tab, prefix, testid: "{testid}-tabs", class: "md-tabs", panels: true,
                        on_pick: move |k: String| said_now.set(said(picked(&k).1)) }
                }
                {menu}
            } else {
                span { class: "md-pane-title", "data-testid": "{testid}-title-write", {t!("controls-markdown-write")} }
                div { class: "md-bar-col",
                    span { class: "md-pane-title", "data-testid": "{testid}-title-preview", {t!("common-preview")} }
                    {menu}
                }
            }
        }
    }
}

/// The text area grows with its text, but it cannot be measured while hidden (it would shrink to nothing): it is measured again
/// each time the tab or side by side changes, after the page shows it.
fn use_size_when_shown(view: View, text: String) {
    use_effect(move || {
        let _ = ((view.tab)(), (view.split)());
        autosize(&text);
    });
}

#[component]
pub fn MarkdownControl(
    label: String,
    value: String,
    required: bool,
    description: String,
    testid: String,
    disabled: bool,
    options: Value,
    onchange: EventHandler<String>,
) -> Element {
    let o: Options = read(&options);
    let rows_style = format!("--md-rows:{}", o.rows());
    let allowed = o.preview.unwrap_or(true);
    let view = View {
        tab: use_signal(|| first_tab(allowed, !value.trim().is_empty()).id().to_string()),
        split: use_signal(|| false),
        said: use_signal(String::new),
        focus_to: use_signal(|| None),
    };
    let wide = crate::platform::media::use_min_width(BESIDE)();
    let shown = panes(allowed, view.now(), (view.split)(), wide);
    let p = Panes { ids: ids(&testid), label: label.clone(), value, testid: testid.clone(), tabbed: allowed && !(shown.0 && shown.1), shown };
    use_focus_after(view, (p.ids.text.clone(), p.ids.preview.clone()));
    use_size_when_shown(view, p.ids.text.clone());
    let help = if description.is_empty() { t!("controls-markdown-help") } else { description };
    rsx! {
        div { class: "field md-field", "aria-keyshortcuts": if allowed { Some(SWITCH_TAB) } else { None },
            onkeydown: move |e: KeyboardEvent| {
                let m = e.modifiers();
                if allowed && is_switch_event(&e.key().to_string(), e.code(), m.ctrl() || m.meta(), m.shift(), m.alt()) {
                    e.prevent_default();
                    view.switch();
                }
            },
            // The label and, one pane at a time, the Write and Preview tabs on the same line; the editor is under them.
            div { class: "md-head", "data-testid": "{testid}-head",
                div { class: "label", id: "{testid}-label",
                    "{label}"
                    if required { span { class: "req", "*" } }
                }
                if allowed && p.tabbed { {bar(&p, view, wide)} }
            }
            if allowed && !p.tabbed { {bar(&p, view, wide)} }
            div { class: if shown.0 && shown.1 { "md-editor with-preview" } else { "md-editor" }, style: rows_style,
                {text_pane(&p, &o, disabled, onchange)}
                if allowed { {preview_pane(&p)} }
            }
            // Nobody types in a read-only field: its hint about writing is left out; the hint stands under the editor, as every help text does (issue #1074).
            if !disabled {
                div { class: "description", "{help} "
                    a { class: "md-guide", href: GUIDE, target: "_blank", rel: "noopener noreferrer", "data-testid": "{testid}-guide", {t!("controls-markdown-guide")} }
                }
            }
            span { class: "sr-only", role: "status", "aria-live": "polite", "data-testid": "{testid}-said", "{(view.said)()}" }
        }
    }
}
