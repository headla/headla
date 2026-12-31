//! The `password` sign-in method (admin half): the email and password form of the sign-in page, with "Keep me signed in", the
//! link to recover a password and the code of the second step, and, in the account page, the card that changes the password.

mod account;
mod add;
mod form;
mod inputs;

use super::{MethodGallery, MethodInfo, SignInCtx, SignInView};
use dioxus::prelude::*;

headla_core::registry_entry! {
    /// The view of the password method.
    Password: "password", order 10
}

impl SignInView for Password {
    fn sign_in(&self, c: &SignInCtx) -> Element {
        rsx! { form::PasswordSignIn { demo: c.demo } }
    }

    fn account(&self, _method: &MethodInfo) -> Element {
        rsx! { account::PasswordCard {} }
    }

    fn gallery(&self) -> MethodGallery {
        MethodGallery { info: MethodInfo::password() }
    }
}
