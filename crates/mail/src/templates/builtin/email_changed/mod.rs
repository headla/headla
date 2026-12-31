//! The `email_changed` email template: the notice that the address was changed. The English text is `en.txt` (its first line is
//! `Subject: …`) and `en.html`.

crate::templates::spec::template!(
    "email_changed",
    70,
    ["project", "new_email", "when"],
    include_str!("en.txt"),
    include_str!("en.html")
);
