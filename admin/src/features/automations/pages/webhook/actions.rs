//! What the buttons of the webhook page do: save the form, send a test, make a new key, delete the webhook.

use super::Said;
use crate::app::state::AppState;
use crate::components::Confirm;
use crate::features::automations::api as automations_api;
use crate::features::automations::form::Draft;
use crate::features::automations::Route as Automations;
use crate::i18n::{isolate, t};
use crate::router::Route;
use crate::util::late::set_if_alive;
use dioxus::prelude::*;
use headla_wire::automations::Delivery;

/// What a test delivery says: whether the receiver answered with success, and its status or why not.
pub fn test_text(d: &Delivery) -> (bool, String) {
    let ok = d.status == "ok";
    let text = match (ok, d.http_status, &d.error) {
        (true, Some(s), _) => t!("automations-webhook-the-receiver-answered", status = s),
        (_, _, why) => t!(
            "automations-webhook-the-test-failed",
            reason = isolate(why.as_deref().unwrap_or_default())
        ),
    };
    (ok, text)
}

/// Save the form: the whole of what it shows.
pub fn save(st: AppState, id: String, draft: Signal<Draft>, said: Said) {
    let mut error = said.error;
    error.set(String::new());
    dioxus::core::spawn_forever(async move {
        let body = draft.peek().body();
        match automations_api::update(st, &id, &body).await {
            Ok(_) => {
                st.notify(t!("automations-webhook-saved"), false);
                st.bump();
            }
            Err(e) => {
                set_if_alive(error, e);
            }
        }
    });
}

/// Send a test delivery now and show the answer.
pub fn test(st: AppState, id: String, said: Said) {
    let (mut error, mut tested) = (said.error, said.tested);
    error.set(String::new());
    tested.set(None);
    dioxus::core::spawn_forever(async move {
        match automations_api::send_test(st, &id).await {
            Ok(d) => {
                set_if_alive(tested, Some(test_text(&d)));
                st.bump();
            }
            Err(e) => {
                set_if_alive(error, e);
            }
        }
    });
}

/// Make a new key and show it, once.
pub fn renew(st: AppState, id: String, said: Said) {
    let (mut error, secret) = (said.error, said.secret);
    error.set(String::new());
    dioxus::core::spawn_forever(async move {
        match automations_api::renew_secret(st, &id).await {
            Ok(w) => {
                set_if_alive(secret, w.secret);
            }
            Err(e) => {
                set_if_alive(error, e);
            }
        }
    });
}

/// The question before a delete, and the delete.
#[component]
pub fn ConfirmDelete(id: String, open: Signal<bool>, said: Said) -> Element {
    let st = use_context::<AppState>();
    let (mut open, error) = (open, said.error);
    rsx! {
        Confirm { title: t!("automations-webhook-delete-this-webhook"), text: t!("automations-webhook-it-will-stop-sending-and"),
            confirm_label: t!("common-delete"),
            on_confirm: move |_| {
                let id = id.clone();
                open.set(false);
                dioxus::core::spawn_forever(async move {
                    match automations_api::delete(st, &id).await {
                        Ok(()) => st.navigate(Route::Automations(Automations::Webhooks)),
                        Err(e) => {
                            set_if_alive(error, e);
                        }
                    }
                });
            },
            on_close: move |_| open.set(false) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(status: &str, http: Option<u16>, error: Option<&str>) -> Delivery {
        Delivery {
            status: status.into(),
            http_status: http,
            error: error.map(String::from),
            ..Delivery::default()
        }
    }

    #[test]
    fn a_test_says_what_the_receiver_answered_or_why_it_failed() {
        assert_eq!(
            test_text(&done("ok", Some(204), None)),
            (true, "The receiver answered 204.".to_string())
        );
        assert_eq!(
            test_text(&done(
                "failed",
                Some(500),
                Some("the receiver answered 500")
            )),
            (
                false,
                "The test failed: the receiver answered 500.".to_string()
            )
        );
        assert_eq!(
            test_text(&done("failed", None, Some("connection refused"))),
            (false, "The test failed: connection refused.".to_string())
        );
    }
}
