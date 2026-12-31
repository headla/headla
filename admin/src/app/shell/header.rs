//! The header bar: sidebar button, brand, project name and the signed-in user.

use super::language_menu::LanguageMenu;
use super::theme_menu::ThemeMenu;
use crate::app::state::{layout, prefs, AppState};
use crate::components::icons;
use crate::features::{search, users};
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_wire::users::User;

/// Display name, email and initials of the signed-in user.
fn person(me: &User) -> (String, String, String) {
    let email = me.address().to_string();
    let name = me.name().unwrap_or_default();
    let initials: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    (name, email, initials)
}

/// The signed-in person; a link to their account page, marked as the current page while it is open.
#[component]
fn AccountLink(name: String, email: String, initials: String) -> Element {
    let st = use_context::<AppState>();
    let here = st.route() == Route::Users(users::Route::Account);
    // The title holds the whole name and address, which the bar may cut with dots when it has little room (issue #1967).
    let whole = if email == name || name.is_empty() {
        email.clone()
    } else {
        format!("{name}\n{email}")
    };
    let title = format!(
        "{whole}\n{}",
        t!("shell-header-your-account-password-two-factor")
    );
    rsx! {
        a {
            class: "header-account",
            href: "/admin/account",
            "aria-current": if here { "page" } else { "false" },
            title,
            "data-testid": "account-link",
            onclick: move |e| {
                e.prevent_default();
                st.navigate(Route::Users(users::Route::Account));
            },
            // On a phone only the initials show: the hidden words say it is the person's account (review of #544); text, not a label,
            // so the name a screen reader reads keeps the words on the screen.
            span { class: "sr-only", {t!("users-routes-your-account")} }
            div { class: "avatar", "{initials}" }
            div { class: "header-who",
                div { style: "font-weight:600;font-size:0.8125rem;line-height:1.2", "{name}" }
                // A person with no name is shown by the address: it is said once, not as name and as address.
                if email != name { div { class: "dimmed small", style: "line-height:1.2", "{email}" } }
            }
        }
    }
}

#[component]
pub fn Header() -> Element {
    let st = use_context::<AppState>();
    let me = st.me.read().clone().unwrap_or_default();
    let (name, email, initials) = person(&me.user);
    let project = st.project.read().clone();
    // A phone's menu is open or closed; a wider window's sidebar is wide or icons only.
    let expanded = if layout::is_phone(prefs::window_width()) {
        *st.nav_open.read()
    } else {
        !st.shell.read().nav_collapsed
    };
    rsx! {
        header { class: "header", "data-testid": "app-header",
            button {
                class: "btn btn-default icon-btn nav-toggle",
                r#type: "button",
                "aria-label": if expanded { t!("shell-header-hide-menu") } else { t!("shell-header-show-menu") },
                "aria-keyshortcuts": "[",
                "aria-expanded": if expanded { "true" } else { "false" },
                "data-testid": "toggle-nav",
                onclick: move |_| st.toggle_nav(),
                {icons::icon("panel-left", 18)}
            }
            div { class: "brand",
                {icons::logo()}
                span { class: "brand-name", "Headla" }
            }
            span { class: "header-project", "data-testid": "project-name", "{project}" }
            if *st.demo.read() {
                span {
                    class: "demo-banner",
                    role: "status",
                    title: t!("shell-header-this-project-holds-demo-content"),
                    "data-testid": "demo-banner",
                    {t!("shell-header-demo-project")}
                }
            }
            div { class: "header-spacer" }
            div { class: "header-user",
                // The global search (issue #29): first of the row on a phone; on a wide window drawn in the middle of the bar.
                search::Launcher {}
                LanguageMenu {}
                ThemeMenu {}
                AccountLink { name, email, initials }
                button {
                    class: "btn btn-default",
                    r#type: "button",
                    "aria-label": t!("common-sign-out"),
                    "data-testid": "sign-out",
                    onclick: move |_| {
                        dioxus::core::spawn_forever(async move { st.sign_out().await; });
                    },
                    {icons::icon("log-out", 16)}
                    span { class: "sign-out-label", {t!("common-sign-out")} }
                }
            }
        }
    }
}
