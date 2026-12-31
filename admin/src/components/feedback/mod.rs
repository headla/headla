//! Feedback: what tells a person something: alerts, notifications, the copy button and key caps.

mod alert;
mod announcer;
#[cfg(test)]
mod click_events_tests;
mod copy_button;
mod kbd;
mod loader;
mod not_found;
mod notification;
mod notifications;
mod read_only;

pub use alert::{Alert, ErrorAlert, WarningAlert};
pub use announcer::{use_announce_error, use_announce_refusals, Announcer};
#[cfg(test)]
pub use click_events_tests::{attributes, drawn, press, press_then, Clicks, Drawn};
pub use copy_button::CopyButton;
pub use kbd::Kbd;
pub use loader::Loader;
pub use not_found::NotFound;
pub use notification::Notification;
pub use notifications::{Notifications, Toast};
pub use read_only::ReadOnlyNotice;
