//! The `new_sign_in` email template: the notice of a sign-in from a new device. The English text is `en.txt` (its first line is
//! `Subject: …`) and `en.html`.

crate::templates::spec::template!(
    "new_sign_in",
    40,
    ["project", "when", "device", "ip"],
    include_str!("en.txt"),
    include_str!("en.html")
);
