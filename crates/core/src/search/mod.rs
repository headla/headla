//! The search domain (issue #29): what the project-wide search shares between the server and the admin. The search of one list (its terms, what a
//! term could be, the marks) is `items::search`.

pub mod everywhere;
pub mod language;
pub mod words;
