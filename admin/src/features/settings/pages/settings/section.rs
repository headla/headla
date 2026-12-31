//! The frame of the Settings page: a section (a heading, one line of help, a card), a setting inside it (with a badge when anyone may
//! read it, even before signing in), the list of sections on the left and the save bar that appears only when something changed.

use super::draft::{self, Draft};
use crate::app::state::{AppState, Rights, Writes};
use crate::components::{Tabs, TextField};
use crate::features::settings::api as settings_api;
use crate::i18n::{t, text};
use crate::platform::{dom, focus, measure};
use dioxus::prelude::*;
use headla_core::settings::changers::needs_administrator;
use headla_wire::settings::Settings;

/// One section of the page: `id` is `settings-<id>`; the card keeps its own test id.
#[component]
pub fn Section(
    id: String,
    title: String,
    help: String,
    testid: String,
    /// A card of its own under the section's card.
    #[props(default = VNode::empty())]
    after: Element,
    children: Element,
) -> Element {
    rsx! {
        section { class: "settings-section", id: "settings-{id}", "aria-labelledby": "settings-{id}-title",
            h2 { id: "settings-{id}-title", tabindex: "-1", class: "settings-section-title", "{title}" }
            p { class: "dimmed settings-section-help", "{help}" }
            div { class: "card", "data-testid": "{testid}", {children} }
            {after}
        }
    }
}

/// Is `key` a setting the person may not change? A list of fields on their grant says so (issue #1249), and what they are for a setting that
/// only an administrator changes (issue #1850); a person with no right to change settings is told by the page, and nothing is closed on a guess.
pub fn closed(st: &AppState, key: &str) -> bool {
    let guarded = needs_administrator(draft::grant_name(key)) && st.below_administrator();
    guarded || shut(&Rights::changes(st, "headla:settings"), key)
}

/// Does the list of `writes` leave the setting `key` out?
pub fn shut(writes: &Writes, key: &str) -> bool {
    !writes.field(draft::grant_name(key))
}

/// One setting: its fields, and a badge when `key` is a setting anyone may read. A setting that is [`closed`] to the person is drawn
/// with a disabled fieldset around its fields, so every box in it is locked at once (issue #1249). The fieldset draws no box: the `div` around it
/// is the cell of the grid, as it is for an open setting, because the children of a fieldset can't share the rows of a grid (issue #2001).
#[component]
pub fn Setting(key_name: String, children: Element) -> Element {
    let st = use_context::<AppState>();
    let public = draft::is_public(&key_name);
    let badge = rsx! {
        if public {
            span { class: "badge outline setting-badge", title: t!("settings-public-explain"), "data-testid": "public-{key_name}", {t!("settings-public-badge")} }
        }
    };
    if closed(&st, &key_name) {
        return rsx! {
            div { class: "setting setting-closed", "data-setting": "{key_name}", "data-closed": "true",
                fieldset { class: "setting-lock", disabled: true, {children} }
                {badge}
            }
        };
    }
    rsx! {
        div { class: "setting", "data-setting": "{key_name}",
            {children}
            {badge}
        }
    }
}

/// The list of sections beside the page: a press scrolls to the section and moves the focus to its heading.
#[component]
pub fn SectionList(sections: Vec<(String, String)>) -> Element {
    // The section that was chosen last is the current one (the first, before a choice).
    let mut current = use_signal(String::new);
    let now = if current.read().is_empty() {
        sections.first().map(|s| s.0.clone()).unwrap_or_default()
    } else {
        current.read().clone()
    };
    // The current section follows the page as it is scrolled (the last section whose heading has come near the top); for a moment after a press
    // the section that was pressed stays, until the page has got there.
    let ids: Vec<String> = sections.iter().map(|s| s.0.clone()).collect();
    let mut hold = use_signal(|| 0u8);
    // In the row that scrolls (a phone), the current section is brought into view, whole, whenever it changes.
    let first = sections.first().map(|s| s.0.clone()).unwrap_or_default();
    use_effect(move || {
        let now = current.read().clone();
        let id = if now.is_empty() { first.clone() } else { now };
        dom::scroll_row_to(".settings-nav", &format!("settings-nav-item-{id}"));
    });
    use_future(move || {
        let ids = ids.clone();
        async move {
            loop {
                gloo_timers::future::TimeoutFuture::new(120).await;
                if *hold.peek() > 0 {
                    let left = *hold.peek() - 1;
                    hold.set(left);
                    continue;
                }
                let seen = ids
                    .iter()
                    .rfind(|id| {
                        measure::rect_of(&format!("settings-{id}")).is_some_and(|r| r.y <= 220.0)
                    })
                    .or(ids.first())
                    .cloned()
                    .unwrap_or_default();
                if *current.peek() != seen {
                    current.set(seen);
                }
            }
        }
    });
    // The row is the shared row of tabs, as a navigation (issue #341): a press scrolls to the section and moves the focus to its heading.
    let mut shown = use_signal(String::new);
    if *shown.peek() != now {
        shown.set(now.clone());
    }
    rsx! {
        Tabs {
            tabs: sections,
            active: shown,
            nav: true,
            label: t!("settings-nav-label"),
            prefix: "settings-nav",
            testid: "settings-nav",
            class: "settings-nav",
            on_pick: move |id: String| {
                current.set(id.clone());
                hold.set(6);
                dom::scroll_to(&format!("settings-{id}"));
                focus::focus(&format!("settings-{id}-title"));
            },
        }
    }
}

/// Send the change that saves the draft; say what the server said when a value is refused.
fn save(st: AppState, saved: Settings, draft: Draft) {
    let body = draft::changes(&saved, &draft);
    let name = draft.name.trim().to_string();
    spawn(async move {
        match settings_api::save(st, &body).await {
            Ok(_) => {
                if body.settings.project_name.is_some() {
                    let mut p = st.project;
                    p.set(name);
                }
                if let Some(zone) = &body.settings.default_time_zone {
                    st.follow_project_zone(zone.clone());
                }
                st.notify(t!("settings-settings-settings-saved"), false);
                st.bump();
            }
            Err(e) => st.notify(e, true),
        }
    });
}

/// The bar at the foot of the page: there only while something is changed, over the page so nothing moves when it comes.
#[component]
pub fn SaveBar(saved: Settings, draft: Signal<Draft>) -> Element {
    let st = use_context::<AppState>();
    let mut draft = draft;
    if !draft::is_dirty(&saved, &draft.read()) {
        return rsx! {};
    }
    let (to_save, original) = (saved.clone(), saved.clone());
    rsx! {
        div { class: "save-bar", role: "region", "aria-label": t!("settings-bar-label"), "data-testid": "save-bar",
            span { class: "save-bar-text", {t!("settings-bar-unsaved")} }
            button {
                class: "btn btn-default",
                r#type: "button",
                "data-testid": "settings-discard",
                onclick: move |_| draft.set(Draft::from_saved(&original)),
                {t!("settings-bar-discard")}
            }
            button {
                class: "btn btn-filled",
                r#type: "button",
                "data-testid": "project-save",
                onclick: move |_| save(st, to_save.clone(), draft.read().clone()),
                {t!("common-save")}
            }
        }
    }
}

/// One box of a group of number settings: the name of the setting in the API, the test id of the box, and the message keys of
/// its label, its help and the unit beside it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct NumberSetting {
    pub key: &'static str,
    pub testid: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub unit: &'static str,
}

/// The boxes of a group of number settings (the session limits, the account lock), each in its [`Setting`]; `oninput` gets the
/// place of the box and the text typed.
#[component]
pub fn NumberSettings(
    fields: &'static [NumberSetting],
    typed: Vec<String>,
    oninput: EventHandler<(usize, String)>,
) -> Element {
    rsx! {
        div { class: "stack",
            for (i, (typed, f)) in typed.into_iter().zip(fields).enumerate() {
                Setting { key: "{f.testid}", key_name: f.key,
                    TextField {
                        label: text(f.label, &[]), value: typed, kind: "number", oninput: move |v| oninput.call((i, v)),
                        testid: f.testid, description: text(f.help, &[]), suffix: text(f.unit, &[]),
                    }
                }
            }
        }
    }
}
