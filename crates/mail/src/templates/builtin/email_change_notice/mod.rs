//! The `email_change_notice` email template: the notice sent to the old address that a change was asked for. The English text is `en.txt` (its first line is
//! `Subject: …`) and `en.html`.

crate::templates::spec::template!(
    "email_change_notice",
    60,
    ["project", "new_email", "when"],
    include_str!("en.txt"),
    include_str!("en.html")
);
