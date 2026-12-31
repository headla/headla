//! Where a caller may come from (issue #1173): a role can hold a list of networks, and a caller is refused when one of their own
//! roles, or a role one of these is based on (issue #1197), has a list that does not hold their address. The rule is
//! `headla_access::address_allowed`; this is the one check that asks it, for every request with a token (before it counts as a use of
//! the session or the token), before a sign-in makes a session, links the identity of a provider or counts as a use of one (always
//! after the code of the second factor, issue #1326), before a provider's sign-in makes an account, and before a renewal makes new
//! tokens. It only refuses, so the grants, the denies and the row policies count
//! as before. Administrators are checked like everyone else.
//!
//! The address is the one the API works out with the trusted proxies (`crates/api/src/http/extract/address.rs`).

use super::{tokens, AuthService};
use crate::shared::crud::CrudService;
use headla_access::{address_allowed, Access};
use headla_core::*;

/// The reason of the refusal. It does not say what the list holds.
const NOT_FROM_HERE: &str = "Your role can't be used from this address.";

/// Refuse `caller` with a 403 when a role of theirs may not be used from the address they come from (`caller.ip`). The log names
/// who was refused: the security event of the answer cannot, because the request ends before its caller is known to it.
pub(super) fn check_address(access: &Access, caller: &Caller) -> ApiResult<()> {
    let address = caller.ip.as_deref().and_then(|ip| ip.parse().ok());
    if address_allowed(access, &caller.roles, address) {
        return Ok(());
    }
    let (user, token, ip) = (&caller.user, &caller.token, &caller.ip);
    tracing::warn!(
        event = "role_address_refused",
        ?user,
        ?token,
        ?ip,
        "a role may not be used from this address"
    );
    Err(ApiError::ForbiddenBecause(NOT_FROM_HERE.into()))
}

impl AuthService {
    /// [`check_address`] for the person `user` at the address `ip`, before a session or new tokens are made for them.
    pub(super) async fn check_address_of(&self, user: &str, ip: Option<&str>) -> ApiResult<()> {
        let access = self.access().await?;
        let caller = Caller {
            ip: ip.map(String::from),
            ..access.caller_for(user)
        };
        check_address(&access, &caller)
    }

    /// [`check_address_of`](AuthService::check_address_of) for the person `refresh_token` could renew a session of. A token that is
    /// nobody's passes: the renewal refuses it.
    pub(super) async fn check_address_of_token(
        &self,
        refresh_token: &str,
        ip: Option<&str>,
    ) -> ApiResult<()> {
        let digest = tokens::token_digest(refresh_token);
        match self.sessions.holder(&digest).await? {
            Some(held) => self.check_address_of(&held.user, ip).await,
            None => Ok(()),
        }
    }
}
