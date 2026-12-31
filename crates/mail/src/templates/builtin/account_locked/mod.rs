//! The `account_locked` email template: the account was locked after repeated failed sign-ins (issue #283, review of
//! issue #412). It says when the lock ends by itself and gives a link that sets a new password, which lifts the lock
//! at once. The English text is `en.txt` (its first line is `Subject: …`) and `en.html`.

crate::templates::spec::template!(
    "account_locked",
    25,
    ["project", "link", "minutes", "lock_minutes"],
    include_str!("en.txt"),
    include_str!("en.html")
);
