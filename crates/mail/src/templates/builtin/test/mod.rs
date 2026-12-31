//! The `test` email template: the test message of the email settings. The English text is `en.txt` (its first line is
//! `Subject: …`) and `en.html`.

crate::templates::spec::template!(
    "test",
    80,
    ["project"],
    include_str!("en.txt"),
    include_str!("en.html")
);
