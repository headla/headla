//! Headla's business rules, one service per resource, grouped by domain (the folders of `ARCHITECTURE.md`):
//! validation, permission checks through `headla-access`, cache invalidation and activity logging.
//! Services take no HTTP types and reach the database only through the repository traits of
//! `headla-db`, so they can be tested with fakes. This file only wires the services of the domains
//! together (each domain has a `build`) and re-exports their names. A new service is not added here: it implements
//! [`Wired`] in its domain folder and is reached with [`Services::get`] (issue #297, `shared/wiring.rs`).

pub mod access;
pub mod activity;
pub mod auth;
pub mod automations;
pub mod files;
pub mod items;
pub mod jobs;
pub mod model;
pub mod search;
pub mod settings;
mod shared;
mod system;
#[cfg(test)]
mod testing;
pub mod users;

/// `impl Debug` for a type that holds services, connections or secrets: it names the type and
/// nothing else, so `{:?}` in a log line or a panic message never writes what is inside (issue #91).
#[macro_export]
macro_rules! opaque_debug {
    ($name:ident) => {
        impl ::std::fmt::Debug for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.debug_struct(stringify!($name)).finish_non_exhaustive()
            }
        }
    };
}

/// `impl Debug` that names every field in order and writes `[redacted]` for the ones marked `=> hidden`, so `{:?}` in a log
/// line or a panic message never writes a secret: `redacted_debug!(NewUser: email, password => hidden, roles);`.
#[macro_export]
macro_rules! redacted_debug {
    ($name:ident: $($field:ident $(=> $hidden:ident)?),* $(,)?) => {
        impl ::std::fmt::Debug for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.debug_struct(stringify!($name))
                    $(.field(stringify!($field), $crate::redacted_debug!(@value self.$field $(, $hidden)?)))*
                    .finish()
            }
        }
    };
    (@value $value:expr) => {
        &$value
    };
    (@value $value:expr, hidden) => {
        &"[redacted]"
    };
}

pub use access::{
    AccessPolicyWithRoles, NewRole, RoleDeleted, RolePatch, RoleService, RoleWithMembers,
};
pub use activity::ActivityService;
pub use auth::api_limiter::ApiLimiter;
pub use auth::api_tokens::{ApiTokenService, NewToken};
pub use auth::providers::challenge as pkce_challenge;
/// The key purpose the signing keys of the webhooks are sealed under.
pub const SECRET_PURPOSE_WEBHOOK: &str = automations::SECRET_PURPOSE;
/// The key purpose the client secrets of the sign-in providers are sealed under.
pub const SECRET_PURPOSE_PROVIDER: &str = auth::providers::SECRET_PURPOSE;
pub use auth::sessions::{SessionInfo, SessionService};
pub use auth::setup::SetupService;
pub use auth::twofactor::{
    Enrollment, TwoFactorChecks, TwoFactorRepos, TwoFactorService, TwoFactorStatus, Verifier,
};
pub use auth::{
    AuthRepos, AuthService, Begun, Changed, Finished, Fresh, Intent, Methods, Need, Origin,
    OwnRaise, Params, Proof, ProviderChange, ProviderView, Reauth, Renewal, RenewalGate, Rotation,
    SessionAfterSave, SignInRequest, Tokens, RACE_GRACE_SECS,
};
pub use automations::{Deliverer, WebhookService, WithSecret};
pub use files::{FileService, Upload};
pub use headla_access::{Abilities, FieldRights, GrantRequest, SeenCollection, SeenField};
pub use headla_mail::Outbox;
pub use headla_secrets::Keyring;
pub use items::revisions::RevisionService;
pub use items::{ItemService, Listed};
pub use jobs::JobService;
pub use model::{
    apply_layout, CollectionPatch, FieldPatch, ImportPreview, Imported, NewCollection, OldKeys,
    OldKeysRead, Place, RenameRequest, SchemaService,
};
pub use search::SearchService;
pub use settings::{mail_settings_source, Health, SettingsService, Visible};
pub use shared::context::Context;
pub use shared::crud::CrudService;
pub use shared::request::{caller_is, in_request, in_request_of, Whose};
pub use shared::room::{share_of, Held, Room};
pub use shared::slots::{Slot, Slots};
pub use shared::wiring::{Wired, Wiring};
pub use users::{
    confirm_email_link, AccountService, Invite, Me, NewUser, OwnSession, UserPatch, UserService,
    UserWithRoles,
};

use headla_cache::Cache;
use headla_core::net::hosts::OutboundHosts;
use headla_core::*;
use headla_db::Repositories;
use headla_events::EventBus;
use std::sync::Arc;

/// Every service, sharing one context.
pub struct Services {
    pub ctx: Arc<Context>,
    pub items: ItemService,
    pub files: FileService,
    pub revisions: RevisionService,
    pub users: UserService,
    pub roles: RoleService,
    pub auth: AuthService,
    pub schema: SchemaService,
    pub settings: SettingsService,
    pub activity: ActivityService,
    pub api_tokens: ApiTokenService,
    pub setup: SetupService,
    pub jobs: JobService,
    pub search: SearchService,
    pub webhooks: WebhookService,
    pub sessions: SessionService,
    pub account: AccountService,
    pub two_factor: TwoFactorService,
    repos: Repositories,
    /// The keys the services were built with, for the services that [`Services::get`] builds.
    keys: Keyring,
    /// The services that `lib.rs` does not name, built on first use (issue #297: a new service is one of these).
    built: shared::wiring::Built,
}

crate::opaque_debug!(Services);

impl Services {
    /// Wire the services to repositories and a cache. `secret` signs access tokens and
    /// seals the SMTP password and the two-factor secrets; messages go through `outbox`;
    /// `public_url` is the address links in emails point to.
    pub fn new(
        repos: Repositories,
        cache: Arc<Cache>,
        secret: impl Into<Keyring>,
        outbox: Arc<dyn Outbox>,
        public_url: String,
    ) -> Services {
        let breach = Arc::new(auth::breach::NoSource);
        Services::new_with(
            repos,
            cache,
            (secret.into(), outbox, public_url),
            (breach, OutboundHosts::Every),
        )
    }

    /// [`Services::new`] with a source for the optional breached-password check (without one, the
    /// check, which is off by default, never finds anything) and the hosts that Headla may call.
    pub fn new_with(
        repos: Repositories,
        cache: Arc<Cache>,
        (keys, outbox, public_url): (Keyring, Arc<dyn Outbox>, String),
        network: (Arc<dyn auth::breach::RangeSource>, OutboundHosts),
    ) -> Services {
        Services::new_at(
            repos,
            cache,
            (keys, outbox, public_url),
            network,
            shared::clock::wall(),
        )
    }

    /// [`Services::new_with`] with the time the services ask for given (the tests set it; the server uses the wall clock).
    pub(crate) fn new_at(
        repos: Repositories,
        cache: Arc<Cache>,
        (keys, outbox, public_url): (Keyring, Arc<dyn Outbox>, String),
        (breach, hosts): (Arc<dyn auth::breach::RangeSource>, OutboundHosts),
        clock: shared::clock::Clock,
    ) -> Services {
        let events = Arc::new(EventBus::default());
        let mut context = Context::new(
            repos.snapshots.clone(),
            cache,
            events,
            outbox,
            public_url,
            breach,
        );
        context.clock = clock;
        context.hosts = hosts;
        let ctx = Arc::new(context);
        let a = auth::build(&ctx, &repos, &keys);
        Services {
            items: items::build(&ctx, &repos),
            files: files::build(&ctx, &repos),
            revisions: items::revisions::build(&ctx, &repos),
            users: users::build(&ctx, &repos),
            roles: access::build(&ctx, &repos),
            account: users::build_account(&ctx, &repos, (a.reauth, a.limiter)),
            schema: model::build(&ctx, &repos),
            settings: settings::build(&ctx, &repos, &keys),
            activity: activity::build(&ctx, &repos),
            jobs: jobs::build(&ctx, &repos),
            search: search::build(&ctx, &repos),
            webhooks: automations::build(&ctx, &repos, &keys),
            auth: a.auth,
            two_factor: a.two_factor,
            sessions: a.sessions,
            api_tokens: a.api_tokens,
            setup: a.setup,
            ctx,
            repos,
            keys,
            built: Default::default(),
        }
    }

    /// The services with the files kept by `storage` and accepted within `limits` (without this, files are kept in memory).
    pub fn with_files(
        mut self,
        storage: Arc<dyn files::storage::Storage>,
        limits: headla_core::files::Limits,
    ) -> Services {
        self.files = self.files.configured(storage, limits);
        self
    }

    /// The services of a server that has something to say about where its secret is kept (issue #1503).
    pub fn with_secret_warning(mut self, warning: Option<String>) -> Services {
        self.settings = self.settings.warning_of_the_secret(warning);
        self
    }

    /// Demo content (with its demo logins) for a project that is still empty.
    /// A project that already has a superuser never gets it: false says that nothing was done, so `passwords` open no account.
    /// `saved` is called as soon as the demo administrator exists, because the content that follows can still fail (issue #1690).
    pub async fn seed(
        &self,
        passwords: &DemoPasswords,
        saved: &(dyn Fn() + Sync),
    ) -> ApiResult<bool> {
        if !self.setup.needed().await? {
            return Ok(false);
        }
        system::seed::run(self, passwords, saved).await?;
        Ok(true)
    }

    /// Rebuild every RLS policy; returns the row policies that were skipped.
    pub async fn sync_policies(&self) -> ApiResult<Vec<String>> {
        self.repos.schema.sync_policies().await
    }
}

#[cfg(test)]
mod debug_tests;
