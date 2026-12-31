//! The second factors: what a person types after the password when the account has two-factor sign-in on. One
//! module per factor in this folder, each with `pub static ENTRY` of a type that implements `SecondFactor`; the
//! list is generated from the folder (`headla-registry-build`). The id of a factor is the word the record of how a
//! person signed in uses (`password+totp`, `password+recovery_code`), so it never changes. The [`Verifier`] asks the
//! factor that recognises the code.

use crate::auth::twofactor::Verifier;
use async_trait::async_trait;
use headla_core::presentation::Meta;
use headla_core::{ApiResult, Entry, Registry, User};
use std::sync::OnceLock;

/// A second factor.
#[async_trait]
pub trait SecondFactor: Entry {
    /// What a person reads about the factor.
    fn meta(&self) -> Meta;

    /// Does the typed code look like one of this factor (an authenticator code is six digits)? The factors
    /// are asked in order and the first that recognises the code decides, so the last one takes the rest.
    fn recognises(&self, typed: &str) -> bool;

    /// What `typed` stands for when it is a right code for `user` (the step of an authenticator code, the id of a recovery code);
    /// nothing is used up, so a code that was used already may still be found here.
    async fn find(&self, verifier: &Verifier, user: &User, typed: &str) -> ApiResult<Option<i64>>;

    /// Use up the code [`find`](Self::find) gave; false when it was used before (a code works once).
    async fn use_up(&self, verifier: &Verifier, user: &User, found: i64) -> ApiResult<bool>;
}

include!(concat!(env!("OUT_DIR"), "/factors.rs"));

/// The built-in factors, as a registry of their own.
pub fn builtin() -> Registry<dyn SecondFactor> {
    Registry::new(entries())
}

/// The built-in factors as one shared value.
pub fn shared() -> &'static Registry<dyn SecondFactor> {
    static SHARED: OnceLock<Registry<dyn SecondFactor>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The factor that recognises a typed code.
pub fn recognising(typed: &str) -> Option<&'static dyn SecondFactor> {
    shared().all().iter().copied().find(|f| f.recognises(typed))
}
