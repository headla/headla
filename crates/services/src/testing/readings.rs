//! The fake store of the text size and font people chose (issue #269).

use headla_core::users::reading::Reading;
use headla_core::ApiResult;
use std::collections::HashMap;
use std::sync::Mutex;

/// The choice of each person, by id.
pub type Readings = Mutex<HashMap<String, Reading>>;

/// The choice of `id` (the default one when nothing was saved).
pub fn get(all: &Readings, id: &str) -> ApiResult<Reading> {
    Ok(super::locked(all)?.get(id).cloned().unwrap_or_default())
}

/// Save the words given for `id` and keep the other one, as the database does with one statement that names only the given
/// columns. The answer is what is stored; `on_change` runs only when it changed (only a change is logged).
pub fn set(
    all: &Readings,
    id: &str,
    size: Option<&str>,
    font: Option<&str>,
    on_change: impl FnOnce(),
) -> ApiResult<Reading> {
    let mut all = super::locked(all)?;
    let before = all.get(id).cloned().unwrap_or_default();
    let saved = before.clone().with(size, font);
    all.insert(id.to_string(), saved.clone());
    if saved != before {
        on_change();
    }
    Ok(saved)
}
