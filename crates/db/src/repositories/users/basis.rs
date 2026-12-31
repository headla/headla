//! What a new password was checked against (issue #1294). The check comes first and the write later, after the password rules and the
//! hash; the write compares this with the stored person under the lock of their row, and writes nothing when it is not true any more.

/// The state of the person that allows the new password.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Basis<'a> {
    /// The account has this address: the reset or invite link went to it.
    Address(&'a str),
    /// The account has the password with this hash: the person proved that they know it.
    Password(&'a str),
    /// The account has no password: the person adds their first one.
    NoPassword,
}

impl Basis<'_> {
    /// Is it still true of a person with the address `email` and the password hash `password_hash`?
    pub fn holds(&self, email: &str, password_hash: &str) -> bool {
        match self {
            Basis::Address(checked) => *checked == email,
            Basis::Password(checked) => *checked == password_hash,
            Basis::NoPassword => password_hash.is_empty(),
        }
    }
}

impl std::fmt::Debug for Basis<'_> {
    /// The password hash is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Basis::Address(checked) => f.debug_tuple("Address").field(checked).finish(),
            Basis::Password(_) => f.debug_tuple("Password").field(&"[redacted]").finish(),
            Basis::NoPassword => f.write_str("NoPassword"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Basis;

    /// The closest test is `the_project_a_new_session_and_a_recovery_code_print_without_their_secrets` in `debug_tests.rs`, which has no
    /// line left for another value.
    #[test]
    fn a_basis_prints_without_the_password_hash() {
        let all = [
            Basis::Password("$argon2id$secret"),
            Basis::Address("ann@example.com"),
            Basis::NoPassword,
        ];
        let shown = "[Password(\"[redacted]\"), Address(\"ann@example.com\"), NoPassword]";
        assert_eq!(format!("{all:?}"), shown);
    }
}
