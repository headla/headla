//! What a sign-in view is given and what it gives: the method as the server lists it, and the three places the admin draws one.

use super::provider_account::ProviderAccount;
use super::provider_sign_in::ProviderSignIn;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::Entry;
use headla_wire::auth::Method;

/// A method as `GET /auth/methods` lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct MethodInfo {
    pub id: String,
    pub label: String,
    pub description: String,
    pub icon: String,
    /// `credentials`, `redirect`, `challenge` or `email_link`.
    pub flow: String,
}

impl MethodInfo {
    /// One entry of the list; None when it has no id. A method without a label is named by its id, one without a flow walks
    /// with credentials.
    pub fn from_wire(m: &Method) -> Option<MethodInfo> {
        let or = |text: &str, fallback: &str| {
            if text.is_empty() {
                fallback.to_string()
            } else {
                text.to_string()
            }
        };
        (!m.id.is_empty()).then(|| MethodInfo {
            label: or(&m.label, &m.id),
            description: m.description.clone(),
            icon: m.icon.clone(),
            flow: or(&m.flow, "credentials"),
            id: m.id.clone(),
        })
    }

    /// The password method, as the server describes it: what the page draws when the list can not be read.
    pub fn password() -> MethodInfo {
        MethodInfo {
            id: "password".into(),
            label: t!("common-password"),
            description: t!("auth-methods-password-description"),
            icon: "key-round".into(),
            flow: "credentials".into(),
        }
    }
}

/// What the sign-in page gives the view of a method.
#[derive(Clone, Debug, PartialEq)]
pub struct SignInCtx {
    pub method: MethodInfo,
    /// Drawn for the components gallery: it looks the same and does nothing.
    pub demo: bool,
}

/// The entry of the components gallery: the method to draw, as the server would list it.
#[derive(Clone, Debug, PartialEq)]
pub struct MethodGallery {
    pub info: MethodInfo,
}

impl MethodGallery {
    /// The entry of a method that sends the person to a provider and back, with its label and description.
    pub fn redirect(id: &str, label: String, description: String) -> MethodGallery {
        MethodGallery {
            info: MethodInfo {
                id: id.into(),
                label,
                description,
                icon: "log-in".into(),
                flow: "redirect".into(),
            },
        }
    }
}

/// A sign-in method in the admin. A method that sends the person to a provider and back needs only its gallery entry: the
/// button of the sign-in page and the card of the account page are the shared ones of that flow.
pub trait SignInView: Entry {
    /// What the sign-in page draws for the method: the form, or the button of a method that sends the person away.
    fn sign_in(&self, c: &SignInCtx) -> Element {
        rsx! { ProviderSignIn { method: c.method.clone(), demo: c.demo } }
    }

    /// The row of the method in the account page (changing the password, adding a passkey), or nothing.
    fn account(&self, method: &MethodInfo) -> Element {
        rsx! { ProviderAccount { method: method.clone() } }
    }

    /// The entry of the components gallery.
    fn gallery(&self) -> MethodGallery;
}
