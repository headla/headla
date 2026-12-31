//! The provider settings (issue #127): which providers people may sign in with, and for each its client id and secret, its address and who
//! may sign up. Only an administrator changes them (issue #1850); a person who may change the settings reads them. The server answers anyone
//! else with a refusal, which this page shows.

mod address;
mod card;
mod form;
mod read;

use crate::app::state::AppState;
use crate::components::{ErrorAlert, Loader, PageHead, ReadOnlyNotice};
use crate::features::access::api as access_api;
use crate::features::auth::api::providers;
use crate::i18n::t;
use card::ProviderCard;
use dioxus::prelude::*;
use read::ProviderRead;

#[component]
pub fn ProvidersPage() -> Element {
    let st = use_context::<AppState>();
    let loaded = use_resource(move || async move {
        let _ = (st.version)();
        let all = providers::settings(st).await?;
        // Without the right to list roles, the sign-up role cannot be chosen; the rest still works.
        let roles = access_api::to_name(st).await;
        Ok::<_, String>((all, roles))
    });
    let below = st.below_administrator();
    let body = match &*loaded.read() {
        None => rsx! { Loader {} },
        Some(Err(e)) => rsx! { ErrorAlert { text: e.clone() } },
        Some(Ok((all, roles))) => rsx! {
            div { class: "stack", "data-testid": "providers-page",
                for p in all.iter() {
                    if below {
                        ProviderRead { key: "{p.id}", saved: p.clone(), roles: roles.clone() }
                    } else {
                        ProviderCard { key: "{p.id}-{p.enabled}-{p.secret_saved}", saved: p.clone(), roles: roles.clone() }
                    }
                }
            }
        },
    };
    rsx! {
        PageHead { icon: "log-in", title: t!("auth-providers-title"), subtitle: if below { String::new() } else { t!("auth-providers-subtitle") } }
        if below {
            ReadOnlyNotice { title: t!("auth-providers-read-only"), text: t!("auth-providers-read-only-why") }
        }
        {body}
    }
}
