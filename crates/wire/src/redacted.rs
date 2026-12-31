//! `{:?}` of the request bodies that carry a password writes `[redacted]` for it (issue #91), so a log line or a panic message
//! never holds the secret.

/// `Debug` for a body with a password: the fields are written as they are, the password as `[redacted]` (or not at all when none).
macro_rules! redacted_password {
    ($ty:ident { $($field:ident),+ }) => {
        impl std::fmt::Debug for crate::users::$ty {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($ty))
                    $(.field(stringify!($field), &self.$field))+
                    .field("password", &self.password.as_ref().map(|_| "[redacted]"))
                    .finish()
            }
        }
    };
}

redacted_password!(NewUser {
    email,
    first_name,
    last_name,
    roles
});
redacted_password!(UserChange {
    email,
    first_name,
    last_name,
    roles,
    status
});

#[cfg(test)]
mod tests {
    use crate::users::{NewUser, UserChange};

    // No closest existing test: no other test in this crate formats a body with `{:?}`; this is the first one for issue #91.
    #[test]
    fn debug_output_hides_the_password() {
        let secret = "hunter2-very-secret";
        let new_user = NewUser {
            email: "a@example.com".into(),
            password: Some(secret.into()),
            ..NewUser::default()
        };
        let change = UserChange {
            password: Some(secret.into()),
            status: Some("active".into()),
            ..UserChange::default()
        };
        for text in [format!("{new_user:?}"), format!("{change:?}")] {
            assert!(!text.contains(secret), "password leaked: {text}");
            assert!(text.contains("[redacted]"), "no marker: {text}");
        }
        assert!(format!("{new_user:?}").contains("a@example.com"));
    }
}
