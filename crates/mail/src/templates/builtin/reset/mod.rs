//! The `reset` email template: the link that sets a new password. The English text is `en.txt` (its first line is
//! `Subject: …`) and `en.html`.

crate::templates::spec::template!(
    "reset",
    20,
    ["project", "link", "minutes"],
    include_str!("en.txt"),
    include_str!("en.html")
);
