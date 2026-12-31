//! The sign-in methods: how a person proves who they are. One module per method in this folder, each with
//! `pub static ENTRY` of a type that implements [`AuthMethod`]; the list is generated from the folder
//! (`headla-registry-build`). A method only proves identity and gives a [`Proof`]; every rule about what that proof
//! allows (the rate limit, the one answer to a failure, two-factor after any method, the session, the record of
//! the sign-in, the notice about a new device) is written once, in the engine (`auth/engine.rs`). `password` is
//! the only method today; `/auth/login` is its alias.

use crate::auth::providers::ProviderIdentity;
use async_trait::async_trait;
use headla_core::presentation::{Meta, OptionSpec};
use headla_core::{ApiError, ApiResult, Entry, Registry, User};
use headla_db::UserRepository;
use serde_json::Value;
use std::sync::{Arc, OnceLock};

/// How a method is walked through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// The person gives credentials and the answer is the proof (a password).
    Credentials,
    /// The person is sent to another site and comes back to the callback (OpenID Connect, OAuth).
    Redirect,
    /// The server sets a challenge and the person's device answers (a passkey).
    Challenge,
    /// A link is sent to the person's email address.
    EmailLink,
}

impl Flow {
    /// The word the API uses.
    pub fn word(self) -> &'static str {
        match self {
            Flow::Credentials => "credentials",
            Flow::Redirect => "redirect",
            Flow::Challenge => "challenge",
            Flow::EmailLink => "email_link",
        }
    }
}

/// Who a proof is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    /// An account of this project, by its id.
    Account(String),
    /// A person known to another system: its issuer and their subject there.
    External { issuer: String, subject: String },
}

/// What a method proved.
#[derive(Debug)]
pub struct Proof {
    /// The id of the method.
    pub method: &'static str,
    pub subject: Subject,
    pub email: Option<String>,
    pub email_verified: bool,
    pub name: Option<String>,
    /// How the person proved it, as the words of RFC 8176 (`pwd`) or Headla's own; the factors are added by
    /// the engine.
    pub amr: Vec<&'static str>,
    /// The account the method found, when it knows it (the engine then does not look it up again).
    pub account: Option<User>,
    /// The proof already counts as the second factor (a provider's own multi-factor sign-in, which the administrator trusts): no
    /// code is asked.
    pub second_factor_done: bool,
    /// The identity of a provider's sign-in, which the engine links and records as used at the end (issue #1326).
    pub identity: Option<ProviderIdentity>,
}

/// What `start` leads to.
#[derive(Debug)]
pub enum Step {
    /// The proof, at once.
    Done(Box<Proof>),
    /// Send the person to this address.
    Redirect(String),
    /// A challenge for the person's device.
    Challenge(Value),
    /// A link was sent.
    Sent,
}

/// Why a method gives no proof.
#[derive(Debug)]
pub enum Refusal {
    /// The credentials are not right: the engine records why (`reason`, and the account if there is one)
    /// and answers the same to everyone.
    Rejected {
        reason: &'static str,
        user: Option<Box<User>>,
    },
    /// Something else went wrong; the answer is this error.
    Failed(ApiError),
    /// The method has no such step (a password has no callback).
    Unsupported(&'static str),
}

impl From<ApiError> for Refusal {
    fn from(e: ApiError) -> Refusal {
        Refusal::Failed(e)
    }
}

/// What a method may read from the system.
#[derive(Clone, Copy)]
pub struct Env<'a> {
    pub users: &'a Arc<dyn UserRepository>,
}

impl std::fmt::Debug for Env<'_> {
    /// Names the type only: it holds connections.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Env").finish_non_exhaustive()
    }
}

/// A way to sign in.
#[async_trait]
pub trait AuthMethod: Entry {
    /// What a person reads about the method.
    fn meta(&self) -> Meta;

    /// How the method is walked through.
    fn flow(&self) -> Flow;

    /// The settings of the method (a provider's address, client id and sealed secret).
    fn settings(&self) -> &'static [OptionSpec] {
        &[]
    }

    /// The name the person signs in under, when the input has one: the rate limit counts the attempts by it.
    fn who(&self, _input: &Value) -> Option<String> {
        None
    }

    /// Start the method with what the person gave.
    async fn start(&self, env: Env<'_>, input: &Value) -> Result<Step, Refusal>;

    /// What the method still does once `user` has signed in with `input` and has their session. It cannot fail the sign-in.
    async fn after_sign_in(&self, _env: Env<'_>, _input: &Value, _user: &User) {}

    /// Finish a method that sends the person away and takes them back.
    async fn complete(&self, _env: Env<'_>, _input: &Value) -> Result<Proof, Refusal> {
        Err(Refusal::Unsupported("has no callback"))
    }

    /// Set the method up for a signed-in person (a passkey, a provider account).
    async fn enrol(&self, _env: Env<'_>, _input: &Value) -> ApiResult<()> {
        Err(ApiError::RouteNotFound(
            "This sign-in method cannot be set up this way.".to_string(),
        ))
    }

    /// What a provider kind brings (its address, what it asks for): the engine walks a method that has one through the redirect
    /// flow (`auth/providers`), so the method itself has no `start` or `complete`.
    fn preset(&self) -> Option<crate::auth::providers::Preset> {
        None
    }

    /// Does the method already count as two factors (a passkey with a device check), so that no code is asked?
    fn covers_second_factor(&self) -> bool {
        false
    }
}

/// A sign-in method that is a provider of the redirect flow (`auth/providers`): a preset (its address, what it asks for) and
/// what a person reads about it. The settings an administrator gives it, and everything about the flow, are shared, so the
/// kinds differ only in these values (issue #531).
#[derive(Debug)]
pub struct RedirectMethod {
    id: &'static str,
    order: u16,
    meta: Meta,
    preset: crate::auth::providers::Preset,
}

impl RedirectMethod {
    /// The method `id` at `order` in the list, with what a person reads about it and its preset.
    pub const fn new(
        (id, order): (&'static str, u16),
        meta: Meta,
        preset: crate::auth::providers::Preset,
    ) -> Self {
        Self {
            id,
            order,
            meta,
            preset,
        }
    }
}

impl Entry for RedirectMethod {
    fn id(&self) -> &'static str {
        self.id
    }

    fn order(&self) -> u16 {
        self.order
    }
}

#[async_trait]
impl AuthMethod for RedirectMethod {
    fn meta(&self) -> Meta {
        self.meta
    }

    fn flow(&self) -> Flow {
        Flow::Redirect
    }

    fn preset(&self) -> Option<crate::auth::providers::Preset> {
        Some(self.preset)
    }

    async fn start(&self, _: Env<'_>, _: &Value) -> Result<Step, Refusal> {
        Err(Refusal::Unsupported("starts through the redirect flow"))
    }
}

include!(concat!(env!("OUT_DIR"), "/methods.rs"));

/// The built-in methods, as a registry of their own.
pub fn builtin() -> Registry<dyn AuthMethod> {
    Registry::new(entries())
}

/// The built-in methods as one shared value.
pub fn shared() -> &'static Registry<dyn AuthMethod> {
    static SHARED: OnceLock<Registry<dyn AuthMethod>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

#[cfg(test)]
#[path = "methods_tests.rs"]
mod tests;
