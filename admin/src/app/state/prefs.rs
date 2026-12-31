//! Preferences kept in the browser, per signed-in user (local storage): the
//! shell layout and each list's column settings.

use super::AppState;
use crate::platform::storage;
use dioxus::prelude::*;
use serde::de::DeserializeOwned;
use serde::Serialize;

/// `headla.<name>.<user id>`: one entry per user and thing.
pub fn key(st: AppState, name: &str) -> String {
    let me = st.me.peek();
    let user = me.as_ref().map_or("anonymous", |m| m.user.id.as_str());
    key_of(user, name)
}

/// The same for the person `user`, who is not on the page yet.
pub fn key_of(user: &str, name: &str) -> String {
    format!("headla.{name}.{user}")
}

pub fn load<T: DeserializeOwned>(key: &str) -> Option<T> {
    storage::get_json(key)
}

pub fn save<T: Serialize>(key: &str, value: &T) {
    storage::set_json(key, value);
}

pub fn forget(key: &str) {
    storage::remove(key);
}

/// The window's inner width in pixels (1280 when it can't be read).
pub fn window_width() -> u32 {
    crate::platform::media::window_width()
}
