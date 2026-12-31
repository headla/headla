//! The auth domain: sessions, API tokens, the devices a person signed in from, one-time links, the second factor,
//! the first-run setup, and the sign-in providers (linked identities, their settings and the sign-ins in flight).

mod api_tokens;
mod devices;
mod identities;
pub(crate) mod one_time;
mod providers;
mod sessions;
mod setup;
mod two_factor;

pub use api_tokens::{ApiTokenRepository, PgApiTokenRepository};
pub use devices::{DeviceRepository, DeviceSeen, PgDeviceRepository};
pub use identities::{Identity, IdentityRepository, PgIdentityRepository};
pub use one_time::{Consumed, OneTimeRepository, PgOneTimeRepository, Purpose};
pub use providers::{
    Flow, FlowRepository, PgFlowRepository, PgProviderRepository, ProviderRepository, ProviderRow,
};
pub use sessions::{
    Attempt, Holder, NewSession, PgSessionRepository, Race, Renew, Renewed, Rotated,
    SessionRepository, Spent,
};
pub(crate) use setup::only_administrator;
pub use setup::{PgSetupRepository, SetupRepository};
pub use two_factor::{PgTwoFactorRepository, RecoveryCode, TwoFactorRepository};
