//! The sign-in methods of the admin (issue #202): for each method the server lists (`GET /auth/methods`, one module in
//! `services/src/auth/methods`) one module in this folder with `pub static ENTRY` of a type that implements [`SignInView`]: what the
//! sign-in page draws for the method (the form, or the button of a method that sends the person away) and what the account
//! page shows of it. The list of entries is generated from the folder (`build.rs`), so a new method is a new folder here and no
//! edit to the sign-in page or the account page; the completeness test (`crates/arch/tests/registries.rs`) fails for a method of
//! the server that has no folder here, or no gallery entry. The page draws the view of each method by its id, and passes the
//! flow the server names.

pub use super::components::method_view::{MethodGallery, MethodInfo, SignInCtx, SignInView};
pub use super::components::method_views::{AccountMethods, SignInDemo, SignInMethods};

use headla_core::Registry;
use headla_wire::auth::Method;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/signin_methods.rs"));

/// The sign-in views of the admin, as a registry of their own.
pub fn builtin() -> Registry<dyn SignInView> {
    Registry::new(entries())
}

/// The sign-in views of the admin as one shared value.
pub fn shared() -> &'static Registry<dyn SignInView> {
    static SHARED: OnceLock<Registry<dyn SignInView>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The view of the method with this id; None for a method the admin has no view for (the page then leaves it out).
pub fn view(id: &str) -> Option<&'static dyn SignInView> {
    shared().get(id)
}

/// The ids of the methods the admin has a view for, and their labels (what the gallery lists).
pub fn labels() -> Vec<(String, String)> {
    shared()
        .all()
        .iter()
        .map(|v| (v.id().to_string(), v.gallery().info.label))
        .collect()
}

/// The methods `GET /auth/methods` lists, in the order the server gives them. A list with none (or one that could not be read)
/// gives the password method, so a person can always sign in.
pub fn listed(methods: &[Method]) -> Vec<MethodInfo> {
    let found: Vec<MethodInfo> = methods.iter().filter_map(MethodInfo::from_wire).collect();
    if found.is_empty() {
        vec![MethodInfo::password()]
    } else {
        found
    }
}

#[cfg(test)]
#[path = "methods_tests.rs"]
mod tests;
