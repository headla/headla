//! The demo accounts and their passwords (issue #102).
//!
//! A demo project has three logins. Their passwords are **never fixed**: every install makes its
//! own random ones when the demo content is added, they meet the one password policy, only their
//! hash is stored, and they are shown once in the terminal of the person who started the demo.
//! `HEADLA_DEMO_PASSWORD` replaces them with one password of the person's choice, which has to
//! pass the same policy.
//!
//! * OWASP ASVS 5.0.0 V6.3.2: "default user accounts (e.g., "root", "admin", or "sa") are not
//!   present in the application or are disabled" / have no known default password.
//! * ETSI EN 303 645 provision 5.1: "Where passwords are used … they shall be unique per device or
//!   defined by the user" (no universal default password).
//! * CWE-1392 "Use of Default Credentials".

use crate::auth::password_policy::{check_password, required_length, PolicyContext};

/// One demo account: its role, email and name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DemoAccount {
    pub role: &'static str,
    pub email: &'static str,
    pub first_name: &'static str,
    pub last_name: &'static str,
}

/// The ids of the demo roles. They are fixed (demo content only, never a built-in role) so that the self-test and the
/// screenshots can name them by the id the pages use (issue #282).
pub const ADMINISTRATOR_ROLE_ID: &str = "018f0000-0000-7000-8000-00000000000a";
pub const EDITOR_ROLE_ID: &str = "018f0000-0000-7000-8000-00000000000e";
pub const AUTHOR_ROLE_ID: &str = "018f0000-0000-7000-8000-00000000000b";

/// The three demo accounts, in the order they are made and shown.
pub const ACCOUNTS: [DemoAccount; 3] = [
    DemoAccount {
        role: "administrator",
        email: "admin@example.com",
        first_name: "Admin",
        last_name: "User",
    },
    DemoAccount {
        role: "editor",
        email: "editor@example.com",
        first_name: "Erin",
        last_name: "Editor",
    },
    DemoAccount {
        role: "author",
        email: "author@example.com",
        first_name: "Mara",
        last_name: "Lindqvist",
    },
];

/// The password of each demo account, in the order of [`ACCOUNTS`].
#[derive(Clone, PartialEq)]
pub struct DemoPasswords(pub [String; 3]);

/// What the passwords look like in a log: never their text.
impl std::fmt::Debug for DemoPasswords {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DemoPasswords(..)")
    }
}

/// Is `password` fit for `account` under the one password policy?
fn problem(account: &DemoAccount, password: &str) -> Option<String> {
    let ctx = PolicyContext {
        project_name: "Headla Demo",
        email: account.email,
        first_name: account.first_name,
        last_name: account.last_name,
    };
    check_password(password, required_length(0, false), &ctx)
        .err()
        .map(|e| e.public_message())
}

impl DemoPasswords {
    /// One password for every demo account (`HEADLA_DEMO_PASSWORD`), or the first thing the
    /// password policy has against it.
    pub fn same(password: &str) -> Result<DemoPasswords, String> {
        for account in &ACCOUNTS {
            if let Some(why) = problem(account, password) {
                return Err(format!("HEADLA_DEMO_PASSWORD is refused: {why}"));
            }
        }
        Ok(DemoPasswords(std::array::from_fn(|_| password.to_string())))
    }

    /// A different random password for each demo account. It draws until the policy accepts
    /// one for each account; the first draw nearly always passes.
    #[cfg(feature = "server")]
    pub fn random() -> DemoPasswords {
        loop {
            if let Some(passwords) = DemoPasswords::drawn(DRAWS) {
                return passwords;
            }
        }
    }

    /// A random password for each demo account from at most `draws` draws per account, or
    /// None when the policy refused every draw for one of them (the tests' seam: a broken
    /// policy fails a test instead of hanging it, issue #1021).
    #[cfg(feature = "server")]
    pub(crate) fn drawn(draws: usize) -> Option<DemoPasswords> {
        let [a, b, c] = ACCOUNTS
            .each_ref()
            .map(|account| first_fit(draws, |text| problem(account, text).is_none()));
        Some(DemoPasswords([a?, b?, c?]))
    }

    /// The email and password of each account, for showing once.
    pub fn logins(&self) -> Vec<(&'static str, &'static str, &str)> {
        ACCOUNTS
            .iter()
            .zip(&self.0)
            .map(|(a, p)| (a.role, a.email, p.as_str()))
            .collect()
    }

    /// The password of the account with this email.
    pub fn of(&self, email: &str) -> Option<&str> {
        ACCOUNTS
            .iter()
            .position(|a| a.email == email)
            .map(|n| self.0[n].as_str())
    }
}

/// 32 characters, none that look like another (no `l`, `o`, `0`, `1`): five bits each.
#[cfg(feature = "server")]
const ALPHABET: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";

/// Four groups of five characters with dashes: 100 random bits, easy to read and to type.
#[cfg(feature = "server")]
fn random_text() -> String {
    let (a, b) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
    let bytes = a.as_bytes().iter().chain(b.as_bytes()).take(20);
    let letters: Vec<char> = bytes
        .map(|b| char::from(ALPHABET[usize::from(b & 31)]))
        .collect();
    letters
        .chunks(5)
        .map(|g| g.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-")
}

/// Draws per account in one round of [`DemoPasswords::random`].
#[cfg(feature = "server")]
const DRAWS: usize = 64;

/// The first of at most `draws` random texts that `fits` accepts, or None.
#[cfg(feature = "server")]
fn first_fit(draws: usize, fits: impl Fn(&str) -> bool) -> Option<String> {
    (0..draws).map(|_| random_text()).find(|text| fits(text))
}

#[cfg(test)]
#[path = "demo_tests.rs"]
mod tests;
