//! The code that finishes a provider sign-in waiting for its second factor (issues #628 and #749; ASVS 5.0.0 V6.3.1).
//!
//! The limits have three counters in the scope `pending`: the address, the ticket guard of the address (filled by unknown
//! tickets and locked accounts) and the person. Each attempt is taken before the secret it guards is looked at
//! ([`crate::auth::Limiter::take`]): the address's and the guard's before the ticket is read, the person's before the code
//! is checked, so a burst of requests gets no more tries than the same requests one after another. Which taken attempts stay
//! counted as failures depends on the answer:
//!
//! * a ticket that leads nowhere (unknown, of another purpose, its person is gone, issue #753, or not active, or the provider no longer
//!   leads to them: the verified address it would link by changed, issue #1326, or is an administrator's, issue #1850, or it was unlinked, issue #1452) keeps the
//!   address's and the guard's;
//! * a locked account keeps the address's and the guard's, and no code is checked;
//! * a wrong code keeps the address's and the person's;
//! * a right code gives back the address's and the guard's and clears the person, whose attempt is then disarmed
//!   (issue #831: a give-back after the clear would land on a wrong code counted since);
//! * anything else (no code, a fault, a ticket used up meanwhile) gives every attempt back.

use super::identity::ProviderIdentity;
use crate::auth::session::Tokens;
use crate::auth::{AuthService, Counter, Origin};
use crate::users::account_of;
use headla_core::*;
use headla_db::{Consumed, Purpose};

/// The limiter scope of the code that finishes a waiting provider sign-in.
const PENDING: &str = "pending";

/// What became of the code, for the attempts taken before it was checked.
enum Outcome {
    /// The code was not checked, or checking it failed: no attempt counts.
    NotChecked,
    /// The code was wrong.
    Wrong,
    /// The code was right.
    Right,
}

impl AuthService {
    /// Give the code of the second factor to finish a provider sign-in that waited for it.
    pub async fn finish_pending(&self, ticket: &str, otp: &str, from: Origin) -> ApiResult<Tokens> {
        let ip = from.ip.clone().unwrap_or_else(|| "unknown".into());
        self.limiter.flood(&ip)?;
        let counters = [
            Counter::address(PENDING, &ip),
            Counter::person(PENDING, &ip),
        ];
        let [address, guard] = self.limiter.take_all(counters).await?;
        let (link, user) = match self.waiting(ticket).await {
            Ok(Some(found)) => found,
            Ok(None) => {
                self.limiter.keep([address, guard]).await;
                return Err(ApiError::invalid_token());
            }
            Err(e) => {
                self.limiter.give_back([address, guard]).await;
                return Err(e);
            }
        };
        let person = match self.limiter.take(&Counter::person(PENDING, &user.id)).await {
            Ok(person) => person,
            Err(e) => {
                self.limiter.give_back([address, guard]).await;
                return Err(e);
            }
        };
        // A locked account answers like a locked password sign-in, and no code is checked: a waiting ticket is no way
        // past the lock (review of issue #412).
        if self.is_locked(&user) {
            self.limiter.give_back([person]).await;
            self.limiter.keep([address, guard]).await;
            self.rejected("account_locked", &user.email, Some(&user), &from)
                .await;
            return Err(ApiError::invalid_credentials());
        }
        let (answer, outcome) = self.pending_code(&link, &user, (ticket, otp), from).await;
        match outcome {
            Outcome::Right => {
                self.limiter.give_back([address, guard]).await;
                person.disarm();
            }
            Outcome::Wrong => {
                self.limiter.give_back([guard]).await;
                self.limiter.keep([address, person]).await;
            }
            Outcome::NotChecked => self.limiter.give_back([address, guard, person]).await,
        }
        answer
    }

    /// The waiting sign-in of `ticket` and its person; None for a ticket that is not one, or whose person is gone, is not active or is
    /// no longer who the provider leads to (it counts like an unknown ticket, issues #753, #1326 and #1452).
    async fn waiting(&self, ticket: &str) -> ApiResult<Option<(Consumed, User)>> {
        let peeked = self.one_time.peek(ticket).await?;
        let Some(link) = peeked.filter(|c| c.purpose == Purpose::Pending) else {
            return Ok(None);
        };
        let user = account_of(&*self.users, &link.user_id).await?;
        let Some(user) = user.filter(|u| u.status == "active") else {
            return Ok(None);
        };
        if let Some(identity) = ProviderIdentity::of_payload(&link.payload) {
            if !self.still_leads_to(&identity, &user).await? {
                return Ok(None);
            }
        }
        Ok(Some((link, user)))
    }

    /// Check the code of the waiting sign-in `link` and, when it is right, use the ticket up and sign the person in. The
    /// ticket is used up only when the code is right: a wrong code leaves it for the next try, and the limiter counts the tries.
    async fn pending_code(
        &self,
        link: &Consumed,
        user: &User,
        (ticket, otp): (&str, &str),
        from: Origin,
    ) -> (ApiResult<Tokens>, Outcome) {
        let mut parts = link.payload.split('|');
        let id = parts.next().unwrap_or_default();
        let remember = parts.next() == Some("1");
        let Some(method) = self.method(id) else {
            return (Err(ApiError::invalid_token()), Outcome::NotChecked);
        };
        let Some(code) = Some(otp.trim()).filter(|c| !c.is_empty()) else {
            return (Err(ApiError::OtpRequired), Outcome::NotChecked);
        };
        let factor = match self.verifier.accept_factor(user, code).await {
            Ok(Some(factor)) => factor,
            Ok(None) => {
                self.rejected("wrong_otp", &user.email, Some(user), &from)
                    .await;
                return (Err(ApiError::InvalidOtp), Outcome::Wrong);
            }
            Err(e) => return (Err(e), Outcome::NotChecked),
        };
        match self.one_time.consume_full(ticket).await {
            Ok(Some(_)) => {}
            Ok(None) => return (Err(ApiError::invalid_token()), Outcome::NotChecked),
            Err(e) => return (Err(e), Outcome::NotChecked),
        }
        self.limiter.succeeded_in(PENDING, &user.id).await;
        let identity = ProviderIdentity::of_payload(&link.payload);
        let proven = (vec![method.id(), factor], identity.as_ref());
        let tokens = self
            .issue_after_proof(user, proven, &user.email, remember, from)
            .await;
        (tokens, Outcome::Right)
    }
}

#[cfg(test)]
#[path = "pending_tests.rs"]
mod tests;
