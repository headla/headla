//! What the two-factor service is built from: the repositories it works on and the checks of an answer.

use super::Verifier;
use crate::auth::reauth::Reauth;
use crate::auth::Limiter;
use headla_db::{SessionRepository, SettingsRepository, TwoFactorRepository, UserRepository};
use std::sync::Arc;

/// The repositories two-factor sign-in works on.
pub struct TwoFactorRepos {
    pub users: Arc<dyn UserRepository>,
    pub sessions: Arc<dyn SessionRepository>,
    pub settings: Arc<dyn SettingsRepository>,
    pub two_factor: Arc<dyn TwoFactorRepository>,
}

crate::opaque_debug!(TwoFactorRepos);

/// The checks of an answer: the verifier of codes, the limit of wrong ones, and the rule for fresh proof.
pub struct TwoFactorChecks {
    pub verifier: Arc<Verifier>,
    pub limiter: Arc<Limiter>,
    pub reauth: Arc<Reauth>,
}

crate::opaque_debug!(TwoFactorChecks);
