//! The `email_change_confirm` email template: the link sent to a new address to confirm it. The English text is `en.txt` (its first line is
//! `Subject: …`) and `en.html`.

crate::templates::spec::template!(
    "email_change_confirm",
    50,
    ["project", "new_email", "link", "minutes"],
    include_str!("en.txt"),
    include_str!("en.html")
);
