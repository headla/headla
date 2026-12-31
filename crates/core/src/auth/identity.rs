//! The rules about linking sign-in providers to accounts (issue #127; OWASP ASVS 5.0.0 V10, RFC 9700 section 4.4). A provider
//! sign-in never takes over an account because an address matches: an account is linked to a provider only when the person
//! signed in to that account first, or when the provider says the address is verified and the account's address is verified too. The account of an administrator
//! is linked in the first way only (issue #1850): no provider, whoever set it up, leads to it by an address.
//! Pure rules; the services apply them.

/// What a provider said about the person.
#[derive(Debug, Clone, Copy)]
pub struct Claim<'a> {
    pub email: Option<&'a str>,
    /// The provider says the address is verified (`email_verified`; for GitHub, a verified primary address).
    pub email_verified: bool,
}

/// The account that has the address the provider gave.
#[derive(Debug, Clone, Copy)]
pub struct ByEmail<'a> {
    pub id: &'a str,
    /// The person proved they own the address of the account.
    pub verified: bool,
    /// The account holds an administrator's role.
    pub administrator: bool,
}

/// What a provider sign-in leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome<'a> {
    /// The provider's person is linked to this account already: sign in.
    SignIn(&'a str),
    /// The address matches an account and both addresses are verified, and it is no administrator's: link, then sign in.
    LinkAndSignIn(&'a str),
    /// There is no account: make one (when the project allows it).
    SignUp,
    /// An account has the address but it cannot be proven to be the same person, or it is an administrator's: the person has to sign in to the account
    /// first and link the provider from their profile.
    LinkFromAccount,
    /// The provider gave no address, so no account can be made or matched.
    NoEmail,
}

/// Decide what a provider sign-in leads to. `owner` is the account the provider's subject is linked to, if any.
pub fn resolve<'a>(
    owner: Option<&'a str>,
    by_email: Option<ByEmail<'a>>,
    claim: Claim<'_>,
) -> Outcome<'a> {
    if let Some(id) = owner {
        return Outcome::SignIn(id);
    }
    let has_email = claim.email.is_some_and(|e| !e.trim().is_empty());
    match by_email {
        Some(b) if claim.email_verified && b.verified && !b.administrator => {
            Outcome::LinkAndSignIn(b.id)
        }
        Some(_) => Outcome::LinkFromAccount,
        None if has_email => Outcome::SignUp,
        None => Outcome::NoEmail,
    }
}

/// Why a person may not make an account with a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignUpRefusal {
    /// The project does not allow sign-up with this provider.
    Closed,
    /// The address is not from one of the allowed domains.
    Domain,
    /// The provider did not say the address is verified, so anyone could claim it.
    Unverified,
}

/// The domain of an address, lower case.
pub fn domain_of(email: &str) -> String {
    email
        .trim()
        .rsplit_once('@')
        .map(|(_, d)| d.to_lowercase())
        .unwrap_or_default()
}

/// May a person with this address make an account? Sign-up has to be on, the address verified by the provider, and its domain one
/// of the allowed ones when the administrator named some (none named: any).
pub fn may_sign_up(
    enabled: bool,
    allowed: &[String],
    (email, verified): (&str, bool),
) -> Result<(), SignUpRefusal> {
    if !enabled {
        return Err(SignUpRefusal::Closed);
    }
    if !verified {
        return Err(SignUpRefusal::Unverified);
    }
    let domain = domain_of(email);
    let named = allowed
        .iter()
        .any(|a| a.trim().eq_ignore_ascii_case(&domain));
    if allowed.is_empty() || (!domain.is_empty() && named) {
        Ok(())
    } else {
        Err(SignUpRefusal::Domain)
    }
}

/// May a way to sign in be removed? Never the last one: an account keeps its password or at least one other provider.
pub fn may_remove(has_password: bool, identities: usize) -> bool {
    has_password || identities > 1
}

/// Does the provider's own multi-factor sign-in (the `amr` claim has `mfa`, RFC 8176) count as the second factor, as the
/// administrator decided?
pub fn mfa_counts(trusted: bool, amr: &[String]) -> bool {
    trusted && amr.iter().any(|a| a == "mfa")
}

#[cfg(test)]
#[path = "identity_tests.rs"]
mod tests;
