//! The `invite` email template: the invitation of a person to the project. The English text is `en.txt` (its first line is
//! `Subject: …`) and `en.html`.

crate::templates::spec::template!(
    "invite",
    10,
    ["project", "name", "link", "minutes"],
    include_str!("en.txt"),
    include_str!("en.html")
);
