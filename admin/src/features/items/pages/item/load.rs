//! What a load of the item puts into its form (issue #802). Once the page shows the item, nothing the page does by itself replaces what
//! the person typed: a load the person did not ask for brings the stored values as the new starting point and keeps every field they
//! changed. Only a load they asked for (a version put back, a draft published) puts the stored values back in every field.

use super::{values, Editing};
use crate::api::Refused;
use crate::app::state::{AppState, CollectionInfo};
use crate::features::items::api as items_api;
use dioxus::prelude::*;
use std::collections::HashMap;

type Texts = HashMap<String, String>;

/// The form and its starting point after a load that read `stored`; `asked` when the person asked for the stored values (the first
/// load of the page counts as asked).
pub fn after_load(form: &Texts, initial: &Texts, stored: Texts, asked: bool) -> (Texts, Texts) {
    if asked {
        return (stored.clone(), stored);
    }
    let text = |t: &Texts, field: &str| t.get(field).cloned().unwrap_or_default();
    let mut kept = stored.clone();
    for field in form.keys().chain(initial.keys()) {
        if text(form, field) != text(initial, field) {
            kept.insert(field.clone(), text(form, field));
        }
    }
    (kept, stored)
}

/// Put `stored` into the form as its new starting point, keeping what the person typed unless `asked`.
fn fill(ed: Editing, stored: Texts, asked: bool) {
    let Editing {
        mut form,
        mut initial,
        ..
    } = ed;
    let (now, start) = after_load(&form.peek(), &initial.peek(), stored, asked);
    initial.set(start);
    form.set(now);
}

/// Read the item the page shows (the defaults of a new item) and put it into the form, keeping what the person typed unless `asked`.
pub async fn read_into(
    st: AppState,
    info: &CollectionInfo,
    ed: Editing,
    asked: bool,
) -> Result<(), Refused> {
    let Editing {
        mut item_id,
        mut loaded,
        mut item_rights,
        ..
    } = ed;
    // The item the page shows now: a new item saved with "Save and stay" is that item from then on.
    let id = if info.is_single {
        None
    } else {
        *item_id.peek()
    };
    if id.is_none() && !info.is_single {
        fill(ed, values::form_of(info, None), asked);
        loaded.set(None);
        return Ok(());
    }
    let many: Vec<String> = info
        .fields
        .iter()
        .filter(|f| f.no_column())
        .map(|f| f.field.clone())
        .collect();
    let moment = ed.moment(&st);
    let (item, rights) = items_api::one_for_form(st, &info.name, id, &many).await?;
    item_rights.set(Some((moment, rights)));
    fill(ed, values::form_of(info, Some(&item)), asked);
    if let Some(i) = crate::features::items::pages::key_of(&item) {
        item_id.set(Some(i));
    }
    loaded.set(Some(item));
    Ok(())
}

/// Read again what the person may do with the item the page shows, after a save that may have closed it to them (issue #1554). The form
/// stays as it is. When the read fails the rights stay unknown, and nothing that needs them is asked for.
pub async fn read_rights(st: AppState, info: &CollectionInfo, ed: Editing) {
    let (moment, id) = (ed.moment(&st), *ed.item_id.peek());
    if let Ok(rights) = items_api::rights(st, &info.name, id).await {
        let mut item_rights = ed.item_rights;
        item_rights.set(Some((moment, rights)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(pairs: &[(&str, &str)]) -> Texts {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn a_second_load_after_the_form_has_changes_keeps_the_changes() {
        let initial = texts(&[("title", "Form step"), ("slug", "form-step")]);
        let form = texts(&[("title", "Form step 2"), ("slug", "form-step")]);
        // The stored item changed beside the form too: that field follows it, the typed one stays.
        let stored = texts(&[("title", "Form step"), ("slug", "form-step-1")]);
        let (form, initial) = after_load(&form, &initial, stored.clone(), false);
        assert_eq!(form["title"], "Form step 2", "the typed text stays");
        assert_eq!(form["slug"], "form-step-1");
        assert_eq!(
            initial, stored,
            "a later Discard goes back to what is stored"
        );
    }

    #[test]
    fn a_load_the_person_asked_for_puts_the_stored_values_back() {
        let initial = texts(&[("title", "Live")]);
        let form = texts(&[("title", "Typed")]);
        let stored = texts(&[("title", "Restored")]);
        let (form, initial) = after_load(&form, &initial, stored.clone(), true);
        assert_eq!((form, initial), (stored.clone(), stored));
    }

    #[test]
    fn a_load_without_changes_shows_the_stored_values() {
        let before = texts(&[("title", "Old")]);
        let stored = texts(&[("title", "New"), ("slug", "new")]);
        let (form, initial) = after_load(&before, &before, stored.clone(), false);
        assert_eq!((form, initial), (stored.clone(), stored));
    }
}
