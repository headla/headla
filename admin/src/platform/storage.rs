//! Local storage: text kept in the browser under a key. In unit tests, outside the browser, each test keeps
//! its texts in memory.

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window().and_then(|w| w.local_storage().ok().flatten())
}

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    /// The storage of one unit test.
    static MEMORY: std::cell::RefCell<std::collections::HashMap<String, String>> = std::cell::RefCell::default();
}

/// The text kept under `key`.
#[cfg(target_arch = "wasm32")]
pub fn get(key: &str) -> Option<String> {
    storage()?.get_item(key).ok().flatten()
}

/// The text kept under `key`.
#[cfg(not(target_arch = "wasm32"))]
pub fn get(key: &str) -> Option<String> {
    MEMORY.with_borrow(|m| m.get(key).cloned())
}

/// Keep `text` under `key`.
#[cfg(not(target_arch = "wasm32"))]
pub fn set(key: &str, text: &str) {
    MEMORY.with_borrow_mut(|m| m.insert(key.into(), text.into()));
}

/// Keep `text` under `key`.
#[cfg(target_arch = "wasm32")]
pub fn set(key: &str, text: &str) {
    if let Some(s) = storage() {
        let _ = s.set_item(key, text);
    }
}

/// Keep nothing under `key` any longer.
#[cfg(target_arch = "wasm32")]
pub fn remove(key: &str) {
    if let Some(s) = storage() {
        let _ = s.remove_item(key);
    }
}

/// Keep nothing under `key` any longer.
#[cfg(not(target_arch = "wasm32"))]
pub fn remove(key: &str) {
    MEMORY.with_borrow_mut(|m| m.remove(key));
}

/// The value kept under `key` as JSON (nothing when there is none or it does not read).
pub fn get_json<T: serde::de::DeserializeOwned>(key: &str) -> Option<T> {
    serde_json::from_str(&get(key)?).ok()
}

/// Keep `value` under `key` as JSON.
pub fn set_json<T: serde::Serialize>(key: &str, value: &T) {
    if let Ok(text) = serde_json::to_string(value) {
        set(key, &text);
    }
}
