//! The `password_changed` email template: the notice that a password was changed. The English text is `en.txt` (its first line is
//! `Subject: …`) and `en.html`.

crate::templates::spec::template!(
    "password_changed",
    30,
    ["project", "when"],
    include_str!("en.txt"),
    include_str!("en.html")
);
