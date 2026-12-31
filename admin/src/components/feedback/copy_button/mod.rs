//! CopyButton: puts a text on the clipboard and says so ("Copied") through the shared announcer
//! ([`Announcer`], drawn by `components/feedback/notifications.rs`) and on the button itself, in green with a check (the common copy button, issue #407), then
//! goes back to "Copy" after a moment. With `icon_only` the button is the icon alone, and its
//! label is its accessible name and tooltip (issue #263: a copy-only value next to its box).

use crate::components::icons;
use crate::components::Announcer;
use crate::i18n::t;
use crate::platform::clipboard::copy_text;
use dioxus::prelude::*;
use std::time::Duration;

/// How long "Copied" stays.
const SHOWN: Duration = Duration::from_millis(1800);

/// Say the result of a copy aloud: "Copied" politely, "Could not copy" assertively. Without an [`Announcer`] nothing is said.
fn report(announcer: Option<Announcer>, ok: bool) {
    if let Some(a) = announcer {
        let text = if ok {
            t!("components-copy-button-copied")
        } else {
            t!("components-copy-button-could-not-copy")
        };
        a.say(text.to_string(), !ok);
    }
}

#[component]
pub fn CopyButton(
    text: String,
    #[props(default = t!("components-copy-button-copy").to_string())] label: String,
    #[props(default)] testid: String,
    #[props(default)] disabled: bool,
    #[props(default)] icon_only: bool,
    /// Starts in the copied state (a sample in the components gallery); a press still copies and comes back to "Copy".
    #[props(default)]
    copied: bool,
) -> Element {
    let mut copied = use_signal(move || copied);
    let mut failed = use_signal(|| false);
    let announcer = try_use_context::<Announcer>();
    let kind = if icon_only {
        "copy-btn icon-only icon-btn"
    } else {
        "btn-sm copy-btn"
    };
    let mut parts = vec!["btn", "btn-default", kind];
    if copied() {
        parts.push("copied");
    }
    let class = parts.join(" ");
    // What the button says now: "Copied" for a moment after a copy, its own label otherwise.
    let shown = if copied() {
        t!("components-copy-button-copied").to_string()
    } else {
        label.clone()
    };
    // The name of an icon-only button is what it says now; a button with words is named by them.
    let name = icon_only.then(|| shown.clone());
    rsx! {
        button {
            class: "{class}",
            r#type: "button",
            disabled,
            "aria-label": name,
            "data-testid": "{testid}",
            onclick: move |_| {
                let text = text.clone();
                spawn(async move {
                    let ok = copy_text(&text).await;
                    copied.set(ok);
                    failed.set(!ok);
                    report(announcer, ok);
                    gloo_timers::future::sleep(SHOWN).await;
                    copied.set(false);
                    failed.set(false);
                });
            },
            if copied() { {icons::icon("check", 16)} } else { {icons::icon("copy", 16)} }
            if !icon_only {
                span { "{shown}" }
            }
        }
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
