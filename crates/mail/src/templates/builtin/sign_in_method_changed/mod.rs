//! The `sign_in_method_changed` email template: the notice that a way to sign in (a provider) was linked to or unlinked from the
//! account (issue #127). The English text is `en.txt` (its first line is `Subject: …`) and `en.html`.

crate::templates::spec::template!(
    "sign_in_method_changed",
    90,
    ["project", "what", "provider", "when", "ip"],
    include_str!("en.txt"),
    include_str!("en.html")
);
